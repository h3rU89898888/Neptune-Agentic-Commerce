use neptune_agentic_commerce::{
    build_router, encode_digest_hex, generate_tip5_chain, sentinel::MockSentinelVerifier,
    AppState, CloseSessionRequest, CloseSessionResponse, InferenceRequest, InferenceResponse,
    OpenSessionRequest, OpenSessionResponse, PaymentChallenge, HEADER_PREIMAGE,
    HEADER_SESSION_ID,
};
use reqwest::{Client, StatusCode};
use std::sync::Arc;
use tokio::net::TcpListener;
use triton_vm::twenty_first::prelude::{BFieldElement, Digest};

async fn spawn_test_seller_with_state(state: AppState) -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Failed to bind ephemeral port");
    let addr = listener.local_addr().unwrap();

    let app = build_router(state);
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    format!("http://{}", addr)
}

#[tokio::test]
async fn test_full_tip5_x402_private_flow_and_triton_vm_execution() {
    let state = AppState::with_verifier(Arc::new(MockSentinelVerifier::accepting(10_420)));
    let base_url = spawn_test_seller_with_state(state).await;
    let client = Client::new();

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
        root_digest_hex: root_digest_hex.clone(),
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
    }

    let close_res = client
        .post(format!("{}/v1/session/close", base_url))
        .json(&CloseSessionRequest {
            session_id: session_res.session_id,
        })
        .send()
        .await
        .unwrap();

    assert_eq!(close_res.status(), StatusCode::OK);
    let closed: CloseSessionResponse = close_res.json().await.unwrap();
    let batch = closed.settlement_batch;

    assert!(batch.witness_verified_locally);
    assert_eq!(batch.vm_receipt.public_output, vec![1]);
    assert!(batch.vm_receipt.vm_cycles > 0);
    assert_eq!(batch.witness.step_count, 5);
}
