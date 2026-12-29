use neptune_agentic_commerce::{
    build_router, generate_hash_chain, AppState, InferenceRequest, InferenceResponse,
    OpenSessionRequest, OpenSessionResponse, PaymentChallenge, HEADER_PREIMAGE,
    HEADER_SESSION_ID,
};
use reqwest::{Client, StatusCode};
use tokio::net::TcpListener;

/// Helper to spawn an isolated Seller Agent instance on an ephemeral OS port.
async fn spawn_test_seller() -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Failed to bind ephemeral port");
    let addr = listener.local_addr().unwrap();

    let app = build_router(AppState::default());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    format!("http://{}", addr)
}

#[tokio::test]
async fn test_full_x402_private_flow_and_anti_replay_protection() {
    let base_url = spawn_test_seller().await;
    let client = Client::new();

    // 1. Unauthenticated request must trigger HTTP 402 Payment Required
    let initial_req = InferenceRequest {
        model: "triton-llm-70b-private".to_string(),
        prompt: "Initial unauthenticated probe".to_string(),
    };

    let res = client
        .post(format!("{}/v1/inference", base_url))
        .json(&initial_req)
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::PAYMENT_REQUIRED);
    let challenge: PaymentChallenge = res.json().await.unwrap();
    assert_eq!(challenge.protocol, "x402-Private/1.0");
    assert_eq!(challenge.price_per_call_nau, 1_000);

    // 2. Generate 5-step hash chain and open a payment channel
    let total_steps = 5;
    let seed = [7u8; 32];
    let chain = generate_hash_chain(seed, total_steps);
    let root_hash_hex = hex::encode(chain[total_steps]);

    let open_req = OpenSessionRequest {
        utxo_commitment_hex: "0xutxo_test_vault_001".to_string(),
        root_hash_hex,
        total_steps,
        price_per_call_nau: challenge.price_per_call_nau,
    };

    let session_res: OpenSessionResponse = client
        .post(format!("{}/v1/session/open", base_url))
        .json(&open_req)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    assert!(session_res.sentinel_verified);
    assert_eq!(session_res.max_authorized_calls, total_steps);

    // 3. Stream all 5 sequential preimages (H_4 -> H_3 -> H_2 -> H_1 -> H_0)
    for step in 1..=total_steps {
        let preimage_hex = hex::encode(chain[total_steps - step]);
        let req = InferenceRequest {
            model: "triton-llm-70b-private".to_string(),
            prompt: format!("Query #{}", step),
        };

        let paid_res = client
            .post(format!("{}/v1/inference", base_url))
            .header(HEADER_SESSION_ID, session_res.session_id.to_string())
            .header(HEADER_PREIMAGE, &preimage_hex)
            .json(&req)
            .send()
            .await
            .unwrap();

        assert_eq!(paid_res.status(), StatusCode::OK);
        let body: InferenceResponse = paid_res.json().await.unwrap();
        assert_eq!(body.remaining_steps, total_steps - step);
        assert_eq!(body.total_paid_nau, (step as u64) * 1_000);

        // 4. Anti-Replay Check: Re-sending the exact same preimage must fail with HTTP 402
        let replay_res = client
            .post(format!("{}/v1/inference", base_url))
            .header(HEADER_SESSION_ID, session_res.session_id.to_string())
            .header(HEADER_PREIMAGE, &preimage_hex)
            .json(&req)
            .send()
            .await
            .unwrap();

        assert_eq!(
            replay_res.status(),
            StatusCode::PAYMENT_REQUIRED,
            "Replayed preimage at step {} should be rejected!",
            step
        );
    }

    // 5. Budget Exhaustion Check: Next request after 0 remaining steps must fail with HTTP 402
    let exhausted_res = client
        .post(format!("{}/v1/inference", base_url))
        .header(HEADER_SESSION_ID, session_res.session_id.to_string())
        .header(HEADER_PREIMAGE, hex::encode(chain[0]))
        .json(&initial_req)
        .send()
        .await
        .unwrap();

    assert_eq!(exhausted_res.status(), StatusCode::PAYMENT_REQUIRED);
}
