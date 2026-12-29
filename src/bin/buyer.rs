use neptune_agentic_commerce::{
    encode_digest_hex, generate_tip5_chain, CloseSessionRequest, CloseSessionResponse,
    InferenceRequest, InferenceResponse, OpenSessionRequest, OpenSessionResponse,
    PaymentChallenge, HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use rand::Rng;
use reqwest::{Client, StatusCode};
use triton_vm::twenty_first::prelude::{BFieldElement, Digest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base_url = "http://127.0.0.1:8080";
    let client = Client::new();

    println!("==============================================================");
    println!(" Neptune Agentic Commerce - Buyer Agent (v0.3.0 Triton VM)");
    println!("==============================================================\n");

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
        "[1] Received HTTP 402 -> Protocol: {} | Hash: {} | Rate: {} nau/call",
        challenge.protocol, challenge.hash_primitive, challenge.price_per_call_nau
    );

    let total_steps = challenge.min_channel_steps;
    let mut rng = rand::thread_rng();
    let seed = Digest::new([
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
    ]);

    let chain = generate_tip5_chain(seed, total_steps);
    let root_digest_hex = encode_digest_hex(&chain[total_steps]);
    let utxo_commitment_hex = "0xutxo_npt_vault_7a3f9c21b84e01d5".to_string();

    println!(
        "[2] Generated {}-step Tip5 chain | Public Root H_n: {}...",
        total_steps,
        &root_digest_hex[..20]
    );

    let open_req = OpenSessionRequest {
        utxo_commitment_hex,
        root_digest_hex,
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

    for call_num in 1..=5 {
        let preimage_index = total_steps - call_num;
        let preimage_hex = encode_digest_hex(&chain[preimage_index]);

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
            "  Call #{}: Tip5 Verified in {} ns | Paid: {} nau | Remaining: {} steps",
            call_num,
            paid_res.verification_latency_ns,
            paid_res.total_paid_nau,
            paid_res.remaining_steps
        );
    }

    let close_req = CloseSessionRequest {
        session_id: session_res.session_id,
    };
    let closed: CloseSessionResponse = client
        .post(format!("{}/v1/session/close", base_url))
        .json(&close_req)
        .send()
        .await?
        .json()
        .await?;

    println!(
        "\n[4] Channel Closed -> Triton VM Cycles: {} | Public Output: {:?} | L1 Status: {}",
        closed.settlement_batch.vm_receipt.vm_cycles,
        closed.settlement_batch.vm_receipt.public_output,
        closed.broadcast_receipt.status
    );
    Ok(())
}
