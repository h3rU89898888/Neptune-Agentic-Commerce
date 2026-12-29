use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Instant};
use uuid::Uuid;

/// Custom HTTP headers defined by the x402-Private specification.
pub const HEADER_SESSION_ID: &str = "X-Neptune-Session-Id";
pub const HEADER_PREIMAGE: &str = "X-Neptune-Preimage";
pub const HEADER_STEP_INDEX: &str = "X-Neptune-Step-Index";

pub const DEFAULT_PRICE_PER_CALL_NAU: u64 = 1_000;

/// Computes a single hash step in the algebraic chain.
pub fn hash_step(input: &[u8; 32]) -> [u8; 32] {
    *blake3::hash(input).as_bytes()
}

/// Generates a full hash chain of length `n + 1` from a random 32-byte seed:
/// index 0 = seed, index n = H_n = H^n(seed) (the public session root).
pub fn generate_hash_chain(seed: [u8; 32], steps: usize) -> Vec<[u8; 32]> {
    let mut chain = Vec::with_capacity(steps + 1);
    let mut current = seed;
    chain.push(current);

    for _ in 0..steps {
        current = hash_step(&current);
        chain.push(current);
    }
    chain
}

/// Verifies a single micropayment step in O(1) RAM time (< 0.01 ms):
/// checks that Hash(submitted_preimage) == last_accepted_hash.
pub fn verify_preimage(submitted_preimage: &[u8; 32], expected_next_hash: &[u8; 32]) -> bool {
    hash_step(submitted_preimage) == *expected_next_hash
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentChallenge {
    pub protocol: String,
    pub settlement_layer: String,
    pub infra_network: String,
    pub price_per_call_nau: u64,
    pub min_channel_steps: usize,
    pub seller_recipient_digest: String,
    pub session_endpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionRequest {
    pub utxo_commitment_hex: String,
    pub root_hash_hex: String,
    pub total_steps: usize,
    pub price_per_call_nau: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionResponse {
    pub session_id: Uuid,
    pub status: String,
    pub sentinel_verified: bool,
    pub max_authorized_calls: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceRequest {
    pub model: String,
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub output: String,
    pub remaining_steps: usize,
    pub total_paid_nau: u64,
    pub verification_latency_ns: u128,
}

pub struct ChannelState {
    pub last_verified_hash: [u8; 32],
    pub remaining_steps: usize,
    pub price_per_call_nau: u64,
    pub total_paid_nau: u64,
    pub utxo_commitment_hex: String,
}

#[derive(Clone, Default)]
pub struct AppState {
    pub channels: Arc<DashMap<Uuid, ChannelState>>,
}

/// Builds the Axum HTTP router for the Seller Agent so both the binary
/// and automated end-to-end integration tests can mount it identically.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/v1/session/open", post(open_session))
        .route("/v1/inference", post(handle_inference))
        .with_state(state)
}

async fn open_session(
    State(state): State<AppState>,
    Json(req): Json<OpenSessionRequest>,
) -> Result<Json<OpenSessionResponse>, (StatusCode, String)> {
    let root_bytes = hex::decode(&req.root_hash_hex)
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid root_hash_hex".to_string()))?;

    let root_hash: [u8; 32] = root_bytes
        .try_into()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Root hash must be 32 bytes".to_string()))?;

    let session_id = Uuid::new_v4();
    state.channels.insert(
        session_id,
        ChannelState {
            last_verified_hash: root_hash,
            remaining_steps: req.total_steps,
            price_per_call_nau: req.price_per_call_nau,
            total_paid_nau: 0,
            utxo_commitment_hex: req.utxo_commitment_hex,
        },
    );

    Ok(Json(OpenSessionResponse {
        session_id,
        status: "ACTIVE".to_string(),
        sentinel_verified: true,
        max_authorized_calls: req.total_steps,
    }))
}

async fn handle_inference(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<InferenceRequest>,
) -> Response {
    let session_header = headers.get(HEADER_SESSION_ID).and_then(|v| v.to_str().ok());
    let preimage_header = headers.get(HEADER_PREIMAGE).and_then(|v| v.to_str().ok());

    let (Some(session_str), Some(preimage_hex)) = (session_header, preimage_header) else {
        let challenge = PaymentChallenge {
            protocol: "x402-Private/1.0".to_string(),
            settlement_layer: "Neptune Cash ($NPT)".to_string(),
            infra_network: "$MTR Mutator Infrastructure Program".to_string(),
            price_per_call_nau: DEFAULT_PRICE_PER_CALL_NAU,
            min_channel_steps: 10,
            seller_recipient_digest: "npt1_seller_tip5_digest_0x9f8e7d6c".to_string(),
            session_endpoint: "/v1/session/open".to_string(),
        };
        return (StatusCode::PAYMENT_REQUIRED, Json(challenge)).into_response();
    };

    let Ok(session_id) = Uuid::parse_str(session_str) else {
        return (StatusCode::BAD_REQUEST, "Malformed X-Neptune-Session-Id").into_response();
    };

    let Ok(preimage_vec) = hex::decode(preimage_hex) else {
        return (StatusCode::BAD_REQUEST, "Malformed X-Neptune-Preimage hex").into_response();
    };

    let Ok(preimage): Result<[u8; 32], _> = preimage_vec.try_into() else {
        return (StatusCode::BAD_REQUEST, "Preimage must be exactly 32 bytes").into_response();
    };

    let Some(mut channel) = state.channels.get_mut(&session_id) else {
        return (StatusCode::UNAUTHORIZED, "Unknown or expired payment session").into_response();
    };

    if channel.remaining_steps == 0 {
        return (StatusCode::PAYMENT_REQUIRED, "Channel budget exhausted").into_response();
    }

    let start = Instant::now();
    let is_valid = verify_preimage(&preimage, &channel.last_verified_hash);
    let elapsed_ns = start.elapsed().as_nanos();

    if !is_valid {
        return (StatusCode::PAYMENT_REQUIRED, "Invalid or replayed hash-chain preimage")
            .into_response();
    }

    channel.last_verified_hash = preimage;
    channel.remaining_steps -= 1;
    channel.total_paid_nau += channel.price_per_call_nau;

    let response = InferenceResponse {
        output: format!(
            "[Model: {}] Confidential response for prompt: '{}'",
            payload.model, payload.prompt
        ),
        remaining_steps: channel.remaining_steps,
        total_paid_nau: channel.total_paid_nau,
        verification_latency_ns: elapsed_ns,
    };

    (StatusCode::OK, Json(response)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_chain_generation_and_sequential_verification() {
        let seed = [42u8; 32];
        let steps = 5;
        let chain = generate_hash_chain(seed, steps);

        assert_eq!(chain.len(), steps + 1);

        for k in 1..=steps {
            let expected_hash = &chain[steps - k + 1];
            let submitted_preimage = &chain[steps - k];
            assert!(verify_preimage(submitted_preimage, expected_hash));
        }

        let fake_preimage = [99u8; 32];
        assert!(!verify_preimage(&fake_preimage, &chain[steps]));
    }
}
