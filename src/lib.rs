pub mod broadcaster;
pub mod forger;

use serde::{Deserialize, Serialize};
use triton_vm::twenty_first::prelude::{BFieldElement, Digest, Tip5};
use uuid::Uuid;

pub const HEADER_SESSION_ID: &str = "x-session-id";
pub const HEADER_PREIMAGE: &str = "x-preimage";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentChallenge {
    pub session_endpoint: String,
    pub cost_per_call: u64,
    pub currency: String,
    #[serde(default)]
    pub promotion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionRequest {
    pub anchor_digest: String,
    pub deposit_amount: u64,
    #[serde(default)]
    pub promo_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionResponse {
    pub session_id: Uuid,
    pub initial_credits: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceRequest {
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub output: String,
    pub remaining_credits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseSessionRequest {
    pub session_id: Uuid,
    pub final_preimage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseSessionResponse {
    pub session_id: Uuid,
    pub refunded_credits: u64,
    pub status: String,
}

pub type OpenSessionReq = OpenSessionRequest;
pub type OpenSessionRes = OpenSessionResponse;
pub type InferenceReq = InferenceRequest;
pub type InferenceRes = InferenceResponse;
pub type CloseSessionReq = CloseSessionRequest;
pub type CloseSessionRes = CloseSessionResponse;

pub fn encode_digest_hex(digest: &Digest) -> String {
    let bytes: Vec<u8> = digest
        .values()
        .iter()
        .flat_map(|bfe| bfe.value().to_le_bytes())
        .collect();
    hex::encode(bytes)
}

pub fn decode_digest_hex(hex_str: &str) -> Result<Digest, String> {
    let bytes = hex::decode(hex_str).map_err(|e| e.to_string())?;
    if bytes.len() != 40 {
        return Err("Invalid digest byte length".to_string());
    }
    let mut elements = [BFieldElement::new(0); 5];
    for (i, chunk) in bytes.chunks_exact(8).enumerate() {
        let val = u64::from_le_bytes(chunk.try_into().unwrap());
        elements[i] = BFieldElement::new(val);
    }
    Ok(Digest::new(elements))
}

pub fn tip5_hash_step(digest: &Digest) -> Digest {
    Tip5::hash(digest)
}

pub fn hash_tip5_digest(digest: &Digest) -> Digest {
    Tip5::hash(digest)
}

pub fn generate_tip5_chain(seed: Digest, steps: usize) -> Vec<Digest> {
    let mut chain = Vec::with_capacity(steps + 1);
    let mut current = seed;
    chain.push(current);
    for _ in 0..steps {
        current = tip5_hash_step(&current);
        chain.push(current);
    }
    chain
}
