use neptune_agentic_commerce::{build_router, AppState};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let state = AppState::new();
    let app = build_router(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    println!("==========================================================");
    println!(" Neptune Agentic Commerce (x402-Private) v0.4.0");
    println!(" Command Center UI : http://127.0.0.1:8080");
    println!(" Auto-Discovery    : http://127.0.0");
    println!("==========================================================");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
