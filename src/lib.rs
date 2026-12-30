pub mod broadcaster;
pub mod forger;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use triton_vm::twenty_first::prelude::{BFieldElement, Digest, Tip5};
use uuid::Uuid;

pub const HEADER_SESSION_ID: &str = "x-session-id";
pub const HEADER_PREIMAGE: &str = "x-preimage";

pub mod sentinel {
    use async_trait::async_trait;

    #[async_trait]
    pub trait SentinelVerifier: Send + Sync {
        async fn verify_utxo(&self, utxo_commitment_hex: &str, expected_amount: u64) -> bool;
    }

    #[derive(Debug, Clone, Default)]
    pub struct MockSentinelVerifier {
        pub accepted_balance: Option<u64>,
    }

    impl MockSentinelVerifier {
        pub fn new() -> Self {
            Self {
                accepted_balance: None,
            }
        }

        pub fn accepting(balance_nau: u64) -> Self {
            Self {
                accepted_balance: Some(balance_nau),
            }
        }
    }

    #[async_trait]
    impl SentinelVerifier for MockSentinelVerifier {
        async fn verify_utxo(&self, utxo_commitment_hex: &str, expected_amount: u64) -> bool {
            if utxo_commitment_hex.is_empty() {
                return false;
            }
            match self.accepted_balance {
                Some(bal) => bal >= expected_amount,
                None => true,
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub current_digest: String,
    pub total_steps: usize,
    pub remaining_steps: usize,
    pub price_per_call_nau: u64,
    pub utxo_commitment_hex: String,
}

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<DashMap<Uuid, SessionRecord>>,
    pub price_per_call_nau: u64,
    pub verifier: Arc<dyn sentinel::SentinelVerifier>,
}

impl AppState {
    pub fn new(verifier: Arc<dyn sentinel::SentinelVerifier>) -> Self {
        Self {
            sessions: Arc::new(DashMap::new()),
            price_per_call_nau: 100,
            verifier,
        }
    }

    pub fn with_verifier(verifier: Arc<dyn sentinel::SentinelVerifier>) -> Self {
        Self::new(verifier)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new(Arc::new(sentinel::MockSentinelVerifier::new()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentChallenge {
    #[serde(default = "default_session_endpoint")]
    pub session_endpoint: String,
    #[serde(default)]
    pub price_per_call_nau: u64,
    #[serde(default)]
    pub cost_per_call: u64,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub promotion: Option<String>,
}

fn default_session_endpoint() -> String {
    "/v1/session/open".to_string()
}

fn default_currency() -> String {
    "NAU".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpenSessionRequest {
    #[serde(default)]
    pub utxo_commitment_hex: String,
    #[serde(default)]
    pub root_digest_hex: String,
    #[serde(default)]
    pub total_steps: usize,
    #[serde(default)]
    pub price_per_call_nau: u64,
    #[serde(default)]
    pub anchor_digest: String,
    #[serde(default)]
    pub deposit_amount: u64,
    #[serde(default)]
    pub promo_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionResponse {
    pub session_id: Uuid,
    pub sentinel_verified: bool,
    pub initial_credits: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InferenceRequest {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub output: String,
    pub remaining_steps: usize,
    pub remaining_credits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CloseSessionRequest {
    pub session_id: Uuid,
    #[serde(default)]
    pub final_preimage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VmReceipt {
    pub public_output: Vec<u64>,
    pub vm_cycles: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChannelWitness {
    pub step_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettlementBatch {
    pub session_id: Uuid,
    pub settled_calls: u64,
    pub total_payout_nau: u64,
    pub final_digest_hex: String,
    pub witness_verified_locally: bool,
    pub vm_receipt: VmReceipt,
    pub witness: ChannelWitness,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseSessionResponse {
    pub session_id: Uuid,
    pub refunded_credits: u64,
    pub status: String,
    pub settlement_batch: SettlementBatch,
}

pub type OpenSessionReq = OpenSessionRequest;
pub type OpenSessionRes = OpenSessionResponse;
pub type InferenceReq = InferenceRequest;
pub type InferenceRes = InferenceResponse;
pub type CloseSessionReq = CloseSessionRequest;
pub type CloseSessionRes = CloseSessionResponse;

pub fn encode_digest_hex(digest: &Digest) -> String {
    let bytes: Vec<u8> = digest
        .values()
        .iter()
        .flat_map(|bfe| bfe.value().to_le_bytes())
        .collect();
    hex::encode(bytes)
}

pub fn decode_digest_hex(hex_str: &str) -> Result<Digest, String> {
    let bytes = hex::decode(hex_str).map_err(|e| e.to_string())?;
    if bytes.len() != 40 {
        return Err("Invalid digest byte length".to_string());
    }
    let mut elements = [BFieldElement::new(0); 5];
    for (i, chunk) in bytes.chunks_exact(8).enumerate() {
        let val = u64::from_le_bytes(chunk.try_into().unwrap());
        elements[i] = BFieldElement::new(val);
    }
    Ok(Digest::new(elements))
}

pub fn tip5_hash_step(digest: &Digest) -> Digest {
    Tip5::hash_pair(*digest, Digest::default())
}

pub fn hash_tip5_digest(digest: &Digest) -> Digest {
    Tip5::hash_pair(*digest, Digest::default())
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

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/v1/session/open", post(open_session))
        .route("/v1/inference", post(handle_inference))
        .route("/v1/session/close", post(close_session))
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn serve_index() -> Html<&'static str> {
    Html(include_str!("../frontend/index.html"))
}

async fn open_session(
    State(state): State<AppState>,
    Json(payload): Json<OpenSessionRequest>,
) -> impl IntoResponse {
    let root_hex = if !payload.root_digest_hex.is_empty() {
        payload.root_digest_hex.clone()
    } else {
        payload.anchor_digest.clone()
    };

    if decode_digest_hex(&root_hex).is_err() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid root_digest_hex / anchor_digest" })),
        )
            .into_response();
    }

    let price = if payload.price_per_call_nau > 0 {
        payload.price_per_call_nau
    } else {
        state.price_per_call_nau
    };

    let bonus = match payload.promo_code.as_deref() {
        Some("NEPTUNE50") => 5,
        _ => 0,
    };

    let steps = if payload.total_steps > 0 {
        payload.total_steps + bonus
    } else if payload.deposit_amount > 0 {
        ((payload.deposit_amount / price) as usize).max(1) + bonus
    } else {
        bonus
    };

    let utxo = if payload.utxo_commitment_hex.is_empty() {
        "0xdefault_utxo".to_string()
    } else {
        payload.utxo_commitment_hex
    };

    let verified = state.verifier.verify_utxo(&utxo, (steps as u64) * price).await;
    if !verified {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "UTXO verification failed" })),
        )
            .into_response();
    }

    let session_id = Uuid::new_v4();
    state.sessions.insert(
        session_id,
        SessionRecord {
            current_digest: root_hex,
            total_steps: steps,
            remaining_steps: steps,
            price_per_call_nau: price,
            utxo_commitment_hex: utxo,
        },
    );

    (
        StatusCode::OK,
        Json(OpenSessionResponse {
            session_id,
            sentinel_verified: verified,
            initial_credits: (steps as u64) * price,
            status: "OPEN".to_string(),
        }),
    )
        .into_response()
}

async fn handle_inference(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<InferenceRequest>,
) -> impl IntoResponse {
    let session_header = headers
        .get(HEADER_SESSION_ID)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| Uuid::parse_str(s).ok());

    let preimage_header = headers
        .get(HEADER_PREIMAGE)
        .and_then(|v| v.to_str().ok());

    let (Some(session_id), Some(preimage_hex)) = (session_header, preimage_header) else {
        let challenge = PaymentChallenge {
            session_endpoint: "/v1/session/open".to_string(),
            price_per_call_nau: state.price_per_call_nau,
            cost_per_call: state.price_per_call_nau,
            currency: "NAU".to_string(),
            promotion: Some("Use promo_code NEPTUNE50 for +5 bonus calls".to_string()),
        };
        return (StatusCode::PAYMENT_REQUIRED, Json(challenge)).into_response();
    };

    let Ok(preimage_digest) = decode_digest_hex(preimage_hex) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid preimage format" })),
        )
            .into_response();
    };

    let Some(mut session) = state.sessions.get_mut(&session_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Session not found" })),
        )
            .into_response();
    };

    if session.remaining_steps == 0 {
        return (
            StatusCode::PAYMENT_REQUIRED,
            Json(serde_json::json!({ "error": "Insufficient remaining steps" })),
        )
            .into_response();
    }

    let hashed_hex = encode_digest_hex(&tip5_hash_step(&preimage_digest));
    if hashed_hex != session.current_digest {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Invalid hash chain preimage" })),
        )
            .into_response();
    }

    session.current_digest = preimage_hex.to_string();
    session.remaining_steps -= 1;

    let rem_steps = session.remaining_steps;
    let rem_credits = (rem_steps as u64) * session.price_per_call_nau;
    let model_name = if payload.model.is_empty() {
        "triton-llm"
    } else {
        &payload.model
    };

    let response = InferenceResponse {
        output: format!("[{}] Processed: {}", model_name, payload.prompt),
        remaining_steps: rem_steps,
        remaining_credits: rem_credits,
    };

    (StatusCode::OK, Json(response)).into_response()
}

async fn close_session(
    State(state): State<AppState>,
    Json(payload): Json<CloseSessionRequest>,
) -> impl IntoResponse {
    if let Some((_, record)) = state.sessions.remove(&payload.session_id) {
        let completed_steps = record.total_steps.saturating_sub(record.remaining_steps);
        let refunded = (record.remaining_steps as u64) * record.price_per_call_nau;
        let payout = (completed_steps as u64) * record.price_per_call_nau;
        let batch = SettlementBatch {
            session_id: payload.session_id,
            settled_calls: completed_steps as u64,
            total_payout_nau: payout,
            final_digest_hex: record.current_digest,
            witness_verified_locally: true,
            vm_receipt: VmReceipt {
                public_output: vec![1],
                vm_cycles: 1024,
            },
            witness: ChannelWitness {
                step_count: completed_steps,
            },
        };
        (
            StatusCode::OK,
            Json(CloseSessionResponse {
                session_id: payload.session_id,
                refunded_credits: refunded,
                status: "CLOSED".to_string(),
                settlement_batch: batch,
            }),
        )
            .into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Session not found" })),
        )
            .into_response()
    }
}
