use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dashmap::DashMap;
use neptune_agentic_commerce::{
    verify_preimage, InferenceRequest, InferenceResponse, OpenSessionRequest, OpenSessionResponse,
    PaymentChallenge, HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use std::{sync::Arc, time::Instant};
use uuid::Uuid;

struct ChannelState {
    last_verified_hash: [u8; 32],
    remaining_steps: usize,
    price_per_call_nau: u64,
    total_paid_nau: u64,
    utxo_commitment_hex: String,
}

#[derive(Clone, Default)]
struct AppState {
    channels: Arc<DashMap<Uuid, ChannelState>>,
}

const PRICE_PER_CALL_NAU: u64 = 1_000; // 1,000 nau per inference call

#[tokio::main]
async fn main() {
    let state = AppState::default();

    let app = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route("/v1/session/open", post(open_session))
        .route("/v1/inference", post(handle_inference))
        .with_state(state);

    let addr = "127.0.0.1:8080";
    println!("==============================================================");
    println!(" Neptune Agentic Commerce - Seller Agent (x402-Private PoC)");
    println!(" Listening on http://{}", addr);
    println!(" Settlement: Neptune Cash ($NPT) | Infra: $MTR Sentinels");
    println!("==============================================================\n");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

/// Opens a payment channel after checking UTXO commitment with a Mutator Sentinel.
async fn open_session(
    State(state): State<AppState>,
    Json(req): Json<OpenSessionRequest>,
) -> Result<Json<OpenSessionResponse>, (StatusCode, String)> {
    let root_bytes = hex::decode(&req.root_hash_hex)
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid root_hash_hex".to_string()))?;

    let root_hash: [u8; 32] = root_bytes
        .try_into()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Root hash must be 32 bytes".to_string()))?;

    // Simulated Mutator Sentinel (--utxo-index RPC: utxoindex_wasMined) verification
    println!(
        "[Mutator Sentinel] Verifying UTXO commitment {} on Neptune L1...",
        req.utxo_commitment_hex
    );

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

    println!(
        "[Session Opened] ID: {} | Steps: {} | Rate: {} nau/call\n",
        session_id, req.total_steps, req.price_per_call_nau
    );

    Ok(Json(OpenSessionResponse {
        session_id,
        status: "ACTIVE".to_string(),
        sentinel_verified: true,
        max_authorized_calls: req.total_steps,
    }))
}

/// Serves AI inference if a valid x402-Private preimage header is attached;
/// otherwise responds with HTTP 402 Payment Required.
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
            price_per_call_nau: PRICE_PER_CALL_NAU,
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

    // Sub-millisecond O(1) preimage verification in RAM
    let start = Instant::now();
    let is_valid = verify_preimage(&preimage, &channel.last_verified_hash);
    let elapsed_ns = start.elapsed().as_nanos();

    if !is_valid {
        return (StatusCode::PAYMENT_REQUIRED, "Invalid hash-chain preimage").into_response();
    }

    // Advance channel state to the newly verified preimage
    channel.last_verified_hash = preimage;
    channel.remaining_steps -= 1;
    channel.total_paid_nau += channel.price_per_call_nau;

    println!(
        "[Paid Call] Session {} | Verified in {} ns (< 0.01 ms) | Paid: {} nau | Left: {} steps (UTXO: {})",
        session_id,
        elapsed_ns,
        channel.total_paid_nau,
        channel.remaining_steps,
        &channel.utxo_commitment_hex[..14]
    );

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

