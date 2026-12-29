use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Custom HTTP headers defined by the x402-Private specification.
pub const HEADER_SESSION_ID: &str = "X-Neptune-Session-Id";
pub const HEADER_PREIMAGE: &str = "X-Neptune-Preimage";
pub const HEADER_STEP_INDEX: &str = "X-Neptune-Step-Index";

/// Computes a single hash step in the algebraic chain.
/// Note: Phase 1 PoC uses BLAKE3 (32-byte digest) for fast local execution;
/// Phase 2 swaps this directly with `twenty_first::math::tip5::Tip5`.
pub fn hash_step(input: &[u8; 32]) -> [u8; 32] {
    *blake3::hash(input).as_bytes()
}

/// Generates a full hash chain of length `n + 1` from a random 32-byte seed:
/// index 0 = seed, index n = H_n = H^n(seed) (the public session root).
pub fn generate_hash_chain(seed: [u8; 32], steps: usize) -> Vec<[u8; 32]> {
    let mut chain = Vec::with_capacity(steps + 1);
    let mut current = seed;
    chain.push(current);

    for _ in 0..steps {
        current = hash_step(&current);
        chain.push(current);
    }
    chain
}

/// Verifies a single micropayment step in O(1) RAM time (< 0.01 ms):
/// checks that Hash(submitted_preimage) == last_accepted_hash.
pub fn verify_preimage(submitted_preimage: &[u8; 32], expected_next_hash: &[u8; 32]) -> bool {
    hash_step(submitted_preimage) == *expected_next_hash
}

/// Challenge payload returned by Seller Agent on HTTP 402 Payment Required.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentChallenge {
    pub protocol: String,
    pub settlement_layer: String,
    pub infra_network: String,
    pub price_per_call_nau: u64,
    pub min_channel_steps: usize,
    pub seller_recipient_digest: String,
    pub session_endpoint: String,
}

/// Request sent by Buyer Agent to open an off-chain x402-Private channel
/// backed by a budget-capped Neptune Cash UTXO vault.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionRequest {
    pub utxo_commitment_hex: String,
    pub root_hash_hex: String,
    pub total_steps: usize,
    pub price_per_call_nau: u64,
}

/// Response returned by Seller Agent once Mutator Sentinel confirms UTXO validity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSessionResponse {
    pub session_id: Uuid,
    pub status: String,
    pub sentinel_verified: bool,
    pub max_authorized_calls: usize,
}

/// AI inference request payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceRequest {
    pub model: String,
    pub prompt: String,
}

/// AI inference response payload with micro-receipt telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub output: String,
    pub remaining_steps: usize,
    pub total_paid_nau: u64,
    pub verification_latency_ns: u128,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_chain_generation_and_sequential_verification() {
        let seed = [42u8; 32];
        let steps = 5;
        let chain = generate_hash_chain(seed, steps);

        assert_eq!(chain.len(), steps + 1);

        // Verify backwards from H_5 -> H_4 -> ... -> H_0
        for k in 1..=steps {
            let expected_hash = &chain[steps - k + 1];
            let submitted_preimage = &chain[steps - k];
            assert!(
                verify_preimage(submitted_preimage, expected_hash),
                "Failed verification at step {}",
                k
            );
        }

        // Tampered preimage must fail
        let fake_preimage = [99u8; 32];
        assert!(!verify_preimage(&fake_preimage, &chain[steps]));
    }
}

