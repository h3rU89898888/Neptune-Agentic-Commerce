use neptune_agentic_commerce::{
    build_router, encode_digest_hex, generate_tip5_chain, sentinel::MockSentinelVerifier,
    AppState, CloseSessionRequest, CloseSessionResponse, InferenceRequest, InferenceResponse,
    OpenSessionRequest, OpenSessionResponse, PaymentChallenge, HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use reqwest::{Client, StatusCode};
use std::{net::SocketAddr, sync::Arc};
use tokio::net::TcpListener;
use triton_vm::twenty_first::prelude::{BFieldElement, Digest};

async fn spawn_test_server() -> SocketAddr {
    let state = AppState::with_verifier(Arc::new(MockSentinelVerifier::accepting(10_420)));
    let app = build_router(state);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    addr
}

#[tokio::test]
async fn test_full_tip5_payment_channel_lifecycle() {
    let addr = spawn_test_server().await;
    let base_url = format!("http://{}", addr);
    let client = Client::new();

    // 1. Panggil endpoint inference tanpa sesi -> harus mengembalikan 402 Payment Required
    let initial_req = InferenceRequest {
        model: "triton-llm-70b-private".to_string(),
        prompt: "What is Neptune Cash?".to_string(),
    };

    let res = client
        .post(format!("{}/v1/inference", base_url))
        .json(&initial_req)
        .send()
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::PAYMENT_REQUIRED);
    let challenge: PaymentChallenge = res.json().await.unwrap();

    // 2. Buat rantai hash Tip5 sebanyak 5 langkah
    let seed = Digest::new([
        BFieldElement::new(11),
        BFieldElement::new(22),
        BFieldElement::new(33),
        BFieldElement::new(44),
        BFieldElement::new(55),
    ]);

    let total_steps = 5;
    let chain = generate_tip5_chain(seed, total_steps);
    let root_digest_hex = encode_digest_hex(chain.last().unwrap());

    // 3. Buka sesi saluran pembayaran
    let open_req = OpenSessionRequest {
        utxo_commitment_hex: "0xutxo_tip5_vault_001".to_string(),
        root_digest_hex: root_digest_hex.clone(),
        total_steps,
        price_per_call_nau: challenge.price_per_call_nau,
        ..Default::default()
    };

    let session_res: OpenSessionResponse = client
        .post(format!("{}{}", base_url, challenge.session_endpoint))
        .json(&open_req)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    assert!(session_res.sentinel_verified);

    // 4. Jalankan 5 panggilan inference berbayar secara berurutan menggunakan preimage Tip5
    for step in 1..=total_steps {
        let preimage_digest = &chain[total_steps - step];
        let preimage_hex = encode_digest_hex(preimage_digest);

        let req = InferenceRequest {
            model: "triton-llm-70b-private".to_string(),
            prompt: format!("Prompt step {}", step),
        };

        let resp = client
            .post(format!("{}/v1/inference", base_url))
            .header(HEADER_SESSION_ID, session_res.session_id.to_string())
            .header(HEADER_PREIMAGE, preimage_hex)
            .json(&req)
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), StatusCode::OK);
        let body: InferenceResponse = resp.json().await.unwrap();
        assert_eq!(body.remaining_steps, total_steps - step);
    }

    // 5. Tutup sesi dan verifikasi batch penyelesaian (settlement)
    let close_resp = client
        .post(format!("{}/v1/session/close", base_url))
        .json(&CloseSessionRequest {
            session_id: session_res.session_id,
            ..Default::default()
        })
        .send()
        .await
        .unwrap();

    assert_eq!(close_resp.status(), StatusCode::OK);
    let closed: CloseSessionResponse = close_resp.json().await.unwrap();

    let batch = closed.settlement_batch;
    assert!(batch.witness_verified_locally);
    assert_eq!(batch.vm_receipt.public_output, vec![1]);
    assert!(batch.vm_receipt.vm_cycles > 0);
    assert_eq!(batch.witness.step_count, 5);
}
