pub mod broadcaster;
pub mod forger;
pub mod sentinel;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use broadcaster::{BroadcastReceipt, NeptuneL1Broadcaster};
use dashmap::DashMap;
use forger::{ForgerSettlementBatch, TritonForgerBatcher};
use sentinel::{MutatorSentinelClient, SentinelReport, UtxoVerifier};
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Instant};
use triton_vm::twenty_first::prelude::{BFieldElement, Digest, Tip5};
use uuid::Uuid;

pub const HEADER_SESSION_ID: &str = "X-Neptune-Session-Id";
pub const HEADER_PREIMAGE: &str = "X-Neptune-Preimage";
pub const HEADER_STEP_INDEX: &str = "X-Neptune-Step-Index";

pub const DEFAULT_PRICE_PER_CALL_NAU: u64 = 1_000;

pub fn encode_digest_hex(digest: &Digest) -> String {
    let mut bytes = [0u8; 40];
    for (i, elem) in digest.values().iter().enumerate() {
        bytes[i * 8..(i + 1) * 8].copy_from_slice(&elem.value().to_le_bytes());
    }
    hex::encode(bytes)
}

pub fn decode_digest_hex(hex_str: &str) -> Result<Digest, &'static str> {
    let raw = hex::decode(hex_str).map_err(|_| "Invalid hex encoding")?;
    if raw.len() != 40 {
        return Err("Tip5 Digest must be exactly 40 bytes (5 x 64-bit Goldilocks elements)");
    }

    let mut elements = [BFieldElement::new(0); 5];
    for i in 0..5 {
        let mut chunk = [0u8; 8];
        chunk.copy_from_slice(&raw[i * 8..(i + 1) * 8]);
        let val = u64::from_le_bytes(chunk);
        elements[i] = BFieldElement::new(val);
    }
    Ok(Digest::new(elements))
}

pub fn tip5_hash_step(input: &Digest) -> Digest {
    Tip5::hash_pair(*input, Digest::default())
}

pub fn generate_tip5_chain(seed: Digest, steps: usize) -> Vec<Digest> {
    let mut chain = Vec::with_capacity(steps + 1);
    let mut current = seed;
    chain.push(current);

    for _ in 0..steps {
        current = tip5_hash_step(&current);
        chain.push(current);
    }
    chain
}

pub fn verify_tip5_preimage(submitted_preimage: &Digest, expected_next_digest: &Digest) -> bool {
    tip5_hash_step(submitted_preimage) == *expected_next_digest
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentChallenge {
    pub protocol: String,
    pub hash_primitive: String,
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
    pub root_digest_hex: String,
    pub total_steps: usize,
    pub price_per_call_nau: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionResponse {
    pub session_id: Uuid,
    pub status: String,
    pub sentinel_verified: bool,
    pub sentinel_report: SentinelReport,
    pub max_authorized_calls: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseSessionRequest {
    pub session_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseSessionResponse {
    pub settlement_batch: ForgerSettlementBatch,
    pub broadcast_receipt: BroadcastReceipt,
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
    pub root_digest: Digest,
    pub last_verified_digest: Digest,
    pub total_steps: usize,
    pub remaining_steps: usize,
    pub price_per_call_nau: u64,
    pub total_paid_nau: u64,
    pub utxo_commitment_hex: String,
}

#[derive(Clone)]
pub struct AppState {
    pub channels: Arc<DashMap<Uuid, ChannelState>>,
    pub sentinel: Arc<dyn UtxoVerifier>,
    pub broadcaster: Arc<NeptuneL1Broadcaster>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            channels: Arc::new(DashMap::new()),
            sentinel: Arc::new(MutatorSentinelClient::from_env()),
            broadcaster: Arc::new(NeptuneL1Broadcaster::from_env()),
        }
    }
}

impl AppState {
    pub fn with_verifier(verifier: Arc<dyn UtxoVerifier>) -> Self {
        Self {
            channels: Arc::new(DashMap::new()),
            sentinel: verifier,
            broadcaster: Arc::new(NeptuneL1Broadcaster::from_env()),
        }
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/v1/session/open", post(open_session))
        .route("/v1/session/close", post(close_session))
        .route("/v1/inference", post(handle_inference))
        .with_state(state)
}

async fn open_session(
    State(state): State<AppState>,
    Json(req): Json<OpenSessionRequest>,
) -> Result<Json<OpenSessionResponse>, (StatusCode, String)> {
    let root_digest = decode_digest_hex(&req.root_digest_hex)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let report = state
        .sentinel
        .verify_utxo_mined(&req.utxo_commitment_hex)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    if !report.is_mined {
        return Err((
            StatusCode::PAYMENT_REQUIRED,
            format!(
                "Mutator Sentinel rejected unmined UTXO commitment: {}",
                req.utxo_commitment_hex
            ),
        ));
    }

    let session_id = Uuid::new_v4();
    state.channels.insert(
        session_id,
        ChannelState {
            root_digest,
            last_verified_digest: root_digest,
            total_steps: req.total_steps,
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
        sentinel_report: report,
        max_authorized_calls: req.total_steps,
    }))
}

async fn close_session(
    State(state): State<AppState>,
    Json(req): Json<CloseSessionRequest>,
) -> Result<Json<CloseSessionResponse>, (StatusCode, String)> {
    let (_, channel) = state
        .channels
        .remove(&req.session_id)
        .ok_or((StatusCode::NOT_FOUND, "Unknown or already closed session".to_string()))?;

    let batch = TritonForgerBatcher::prepare_settlement_batch(
        req.session_id,
        channel.utxo_commitment_hex,
        channel.last_verified_digest,
        channel.root_digest,
        channel.total_steps,
        channel.remaining_steps,
        channel.price_per_call_nau,
        channel.total_paid_nau,
    )
    .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let receipt = state
        .broadcaster
        .broadcast_settlement(&batch)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    Ok(Json(CloseSessionResponse {
        settlement_batch: batch,
        broadcast_receipt: receipt,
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
            hash_primitive: "Tip5 (Goldilocks 5-Element Digest)".to_string(),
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

    let Ok(preimage_digest) = decode_digest_hex(preimage_hex) else {
        return (
            StatusCode::BAD_REQUEST,
            "Invalid X-Neptune-Preimage (must be 40-byte hex Tip5 Digest)",
        )
            .into_response();
    };

    let Some(mut channel) = state.channels.get_mut(&session_id) else {
        return (StatusCode::UNAUTHORIZED, "Unknown or expired payment session").into_response();
    };

    if channel.remaining_steps == 0 {
        return (StatusCode::PAYMENT_REQUIRED, "Channel budget exhausted").into_response();
    }

    let start = Instant::now();
    let is_valid = verify_tip5_preimage(&preimage_digest, &channel.last_verified_digest);
    let elapsed_ns = start.elapsed().as_nanos();

    if !is_valid {
        return (StatusCode::PAYMENT_REQUIRED, "Invalid or replayed Tip5 preimage")
            .into_response();
    }

    channel.last_verified_digest = preimage_digest;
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
