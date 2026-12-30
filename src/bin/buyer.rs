use neptune_agentic_commerce::{
    encode_digest_hex, generate_tip5_chain, CloseSessionRequest, CloseSessionResponse,
    InferenceRequest, InferenceResponse, OpenSessionRequest, OpenSessionResponse,
    PaymentChallenge, HEADER_PREIMAGE, HEADER_SESSION_ID,
};
use rand::Rng;
use reqwest::{Client, Response, StatusCode};
use triton_vm::twenty_first::prelude::{BFieldElement, Digest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base_url =
        std::env::var("SELLER_URL").unwrap_or_else(|_| "http://127.0.0.1:3000".to_string());
    let client = Client::new();

    let initial_req = InferenceRequest {
        prompt: "Hello Neptune Cash Agent".to_string(),
    };

    let res: Response = client
        .post(format!("{}/v1/inference", base_url))
        .json(&initial_req)
        .send()
        .await?;

    if res.status() != StatusCode::PAYMENT_REQUIRED {
        println!("Unexpected status: {}", res.status());
        return Ok(());
    }

    let challenge: PaymentChallenge = res.json().await?;

    let mut rng = rand::thread_rng();
    let seed = Digest::new([
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
        BFieldElement::new(rng.gen()),
    ]);

    let chain = generate_tip5_chain(seed, 5);
    let anchor_hex = encode_digest_hex(chain.last().unwrap());

    let open_req = OpenSessionRequest {
        anchor_digest: anchor_hex,
        deposit_amount: challenge.cost_per_call * 5,
        promo_code: None,
    };

    let session_res: OpenSessionResponse = client
        .post(format!("{}{}", base_url, challenge.session_endpoint))
        .json(&open_req)
        .send()
        .await?
        .json()
        .await?;

    let preimage_hex = encode_digest_hex(&chain[chain.len() - 2]);
    let req_body = InferenceRequest {
        prompt: "Paid inference request".to_string(),
    };

    let paid_res: InferenceResponse = client
        .post(format!("{}/v1/inference", base_url))
        .header(HEADER_SESSION_ID, session_res.session_id.to_string())
        .header(HEADER_PREIMAGE, preimage_hex.clone())
        .json(&req_body)
        .send()
        .await?
        .json()
        .await?;

    println!("Inference response: {:?}", paid_res);

    let close_req = CloseSessionRequest {
        session_id: session_res.session_id,
        final_preimage: preimage_hex,
    };

    let closed: CloseSessionResponse = client
        .post(format!("{}/v1/session/close", base_url))
        .json(&close_req)
        .send()
        .await?
        .json()
        .await?;

    println!("Session closed: {:?}", closed);
    Ok(())
}
