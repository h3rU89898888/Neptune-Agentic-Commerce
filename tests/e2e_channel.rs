use neptune_agentic_commerce::{
    build_router, encode_digest_hex, generate_tip5_chain, AppState, InferenceRequest,
    InferenceResponse, OpenSessionRequest, OpenSessionResponse, PaymentChallenge,
    HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use reqwest::{Client, StatusCode};
use tokio::net::TcpListener;
use twenty_first::prelude::{BFieldElement, Digest};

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
async fn test_full_tip5_x402_private_flow_and_anti_replay() {
    let base_url = spawn_test_seller().await;
    let client = Client::new();

    // 1. Unauthenticated probe must return HTTP 402 Payment Required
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
    assert!(challenge.hash_primitive.contains("Tip5"));

    // 2. Generate 5-step post-quantum Tip5 hash chain and open channel
    let total_steps = 5;
    let seed = Digest::new([
        BFieldElement::new(101),
        BFieldElement::new(202),
        BFieldElement::new(303),
        BFieldElement::new(404),
        BFieldElement::new(505),
    ]);
    let chain = generate_tip5_chain(seed, total_steps);
    let root_digest_hex = encode_digest_hex(&chain[total_steps]);

    let open_req = OpenSessionRequest {
        utxo_commitment_hex: "0xutxo_tip5_vault_001".to_string(),
        root_digest_hex,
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

    // 3. Stream all 5 sequential Tip5 preimages
    for step in 1..=total_steps {
        let preimage_hex = encode_digest_hex(&chain[total_steps - step]);
        let req = InferenceRequest {
            model: "triton-llm-70b-private".to_string(),
            prompt: format!("Tip5 Query #{}", step),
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

        // 4. Anti-Replay Check: Re-sending same Tip5 preimage must be rejected
        let replay_res = client
            .post(format!("{}/v1/inference", base_url))
            .header(HEADER_SESSION_ID, session_res.session_id.to_string())
            .header(HEADER_PREIMAGE, &preimage_hex)
            .json(&req)
            .send()
            .await
            .unwrap();

        assert_eq!(replay_res.status(), StatusCode::PAYMENT_REQUIRED);
    }

    // 5. Budget Exhaustion Check
    let exhausted_res = client
        .post(format!("{}/v1/inference", base_url))
        .header(HEADER_SESSION_ID, session_res.session_id.to_string())
        .header(HEADER_PREIMAGE, encode_digest_hex(&chain[0]))
        .json(&initial_req)
        .send()
        .await
        .unwrap();

    assert_eq!(exhausted_res.status(), StatusCode::PAYMENT_REQUIRED);
}
