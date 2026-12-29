use neptune_agentic_commerce::{build_router, AppState};

#[tokio::main]
async fn main() {
    let state = AppState::default();
    let app = build_router(state);

    let addr = "127.0.0.1:8080";
    println!("==============================================================");
    println!(" Neptune Agentic Commerce - Seller Agent (x402-Private PoC)");
    println!(" Listening on http://{}", addr);
    println!(" Settlement: Neptune Cash ($NPT) | Infra: $MTR Sentinels");
    println!("==============================================================\n");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
