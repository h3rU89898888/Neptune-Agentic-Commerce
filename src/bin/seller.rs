use neptune_agentic_commerce::{build_router, AppState};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let state = AppState::default();
    let app = build_router(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Neptune Cash Seller server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
