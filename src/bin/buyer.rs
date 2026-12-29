use neptune_agentic_commerce::{
    generate_hash_chain, InferenceRequest, InferenceResponse, OpenSessionRequest,
    OpenSessionResponse, PaymentChallenge, HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use rand::RngCore;
use reqwest::{Client, StatusCode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base_url = "http://127.0.0.1:8080";
    let client = Client::new();

    println!("==============================================================");
    println!(" Neptune Agentic Commerce - Buyer Agent (Autonomous AI Client)");
    println!("==============================================================\n");

    // Step 1: Probe Seller API without payment headers to receive HTTP 402 challenge
    let probe_req = InferenceRequest {
        model: "triton-llm-70b-private".to_string(),
        prompt: "Synthesize proprietary alpha signal #1".to_string(),
    };

    let res = client
        .post(format!("{}/v1/inference", base_url))
        .json(&probe_req)
        .send()
        .await?;

    if res.status() != StatusCode::PAYMENT_REQUIRED {
        println!("Unexpected status: {}", res.status());
        return Ok(());
    }

    let challenge: PaymentChallenge = res.json().await?;
    println!(
        "[1] Received HTTP 402 Challenge -> Protocol: {} | Rate: {} nau/call | Min steps: {}",
        challenge.protocol, challenge.price_per_call_nau, challenge.min_channel_steps
    );

    // Step 2: Generate local algebraic hash chain H_0 .. H_n from 32-byte secret seed
    let total_steps = challenge.min_channel_steps;
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);

    let chain = generate_hash_chain(seed, total_steps);
    let root_hash_hex = hex::encode(chain[total_steps]);

    // Simulated Neptune Cash UTXO commitment locked with agentic_vault.tasm
    let utxo_commitment_hex = "0xutxo_npt_vault_7a3f9c21b84e01d5".to_string();

    println!(
        "[2] Generated {}-step hash chain | Public Root H_n: {}...",
        total_steps,
        &root_hash_hex[..16]
    );

    // Step 3: Open x402-Private session with Seller Agent
    let open_req = OpenSessionRequest {
        utxo_commitment_hex,
        root_hash_hex,
        total_steps,
        price_per_call_nau: challenge.price_per_call_nau,
    };

    let session_res: OpenSessionResponse = client
        .post(format!("{}{}", base_url, challenge.session_endpoint))
        .json(&open_req)
        .send()
        .await?
        .json()
        .await?;

    println!(
        "[3] Session Opened -> ID: {} | Sentinel Verified: {}\n",
        session_res.session_id, session_res.sentinel_verified
    );

    // Step 4: Stream sequential preimages (H_{n-1}, H_{n-2}, ...) across 5 rapid API calls
    for call_num in 1..=5 {
        let preimage_index = total_steps - call_num;
        let preimage_hex = hex::encode(chain[preimage_index]);

        let req_body = InferenceRequest {
            model: "triton-llm-70b-private".to_string(),
            prompt: format!("Confidential R&D inference query #{}", call_num),
        };

        let paid_res: InferenceResponse = client
            .post(format!("{}/v1/inference", base_url))
            .header(HEADER_SESSION_ID, session_res.session_id.to_string())
            .header(HEADER_PREIMAGE, preimage_hex)
            .json(&req_body)
            .send()
            .await?
            .json()
            .await?;

        println!(
            "  Call #{}: Verified in {} ns | Total Paid: {} nau | Remaining: {} steps",
            call_num,
            paid_res.verification_latency_ns,
            paid_res.total_paid_nau,
            paid_res.remaining_steps
        );
    }

    println!("\n[4] Completed 5 sub-millisecond micropayments. Ready for Triton Forger batch settlement.");
    Ok(())
}

