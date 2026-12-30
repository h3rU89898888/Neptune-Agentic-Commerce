use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use dashmap::DashMap;
use neptune_agentic_commerce::{
    decode_digest_hex, encode_digest_hex, hash_tip5_digest, CloseSessionRequest,
    CloseSessionResponse, InferenceRequest, InferenceResponse, OpenSessionRequest,
    OpenSessionResponse, PaymentChallenge, HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use std::{net::SocketAddr, sync::Arc};
use tower_http::cors::CorsLayer;
use uuid::Uuid;

#[derive(Debug, Clone)]
struct SessionRecord {
    current_digest: String,
    remaining_credits: u64,
}

#[derive(Clone)]
struct AppState {
    sessions: Arc<DashMap<Uuid, SessionRecord>>,
    cost_per_call: u64,
}

#[tokio::main]
async fn main() {
    let state = AppState {
        sessions: Arc::new(DashMap::new()),
        cost_per_call: 10,
    };

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/v1/session/open", post(open_session))
        .route("/v1/inference", post(handle_inference))
        .route("/v1/session/close", post(close_session))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Neptune Cash Seller server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn serve_index() -> Html<&'static str> {
    Html(include_str!("../../frontend/index.html"))
}

async fn open_session(
    State(state): State<AppState>,
    Json(payload): Json<OpenSessionRequest>,
) -> impl IntoResponse {
    if decode_digest_hex(&payload.anchor_digest).is_err() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid anchor_digest" })),
        )
            .into_response();
    }

    let bonus = match payload.promo_code.as_deref() {
        Some("NEPTUNE50") => 50,
        _ => 0,
    };

    let session_id = Uuid::new_v4();
    let total_credits = payload.deposit_amount + bonus;

    state.sessions.insert(
        session_id,
        SessionRecord {
            current_digest: payload.anchor_digest,
            remaining_credits: total_credits,
        },
    );

    (
        StatusCode::OK,
        Json(OpenSessionResponse {
            session_id,
            initial_credits: total_credits,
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
            cost_per_call: state.cost_per_call,
            currency: "NPT".to_string(),
            promotion: Some("Use promo_code NEPTUNE50 for +50 bonus credits".to_string()),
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

    if session.remaining_credits < state.cost_per_call {
        return (
            StatusCode::PAYMENT_REQUIRED,
            Json(serde_json::json!({ "error": "Insufficient credits" })),
        )
            .into_response();
    }

    let hashed_hex = encode_digest_hex(&hash_tip5_digest(&preimage_digest));
    if hashed_hex != session.current_digest {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Invalid hash chain preimage" })),
        )
            .into_response();
    }

    session.current_digest = preimage_hex.to_string();
    session.remaining_credits -= state.cost_per_call;

    let response = InferenceResponse {
        output: format!("Processed by Neptune Cash v0.4.0: {}", payload.prompt),
        remaining_credits: session.remaining_credits,
    };

    (StatusCode::OK, Json(response)).into_response()
}

async fn close_session(
    State(state): State<AppState>,
    Json(payload): Json<CloseSessionRequest>,
) -> impl IntoResponse {
    if let Some((_, record)) = state.sessions.remove(&payload.session_id) {
        (
            StatusCode::OK,
            Json(CloseSessionResponse {
                session_id: payload.session_id,
                refunded_credits: record.remaining_credits,
                status: "CLOSED".to_string(),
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
