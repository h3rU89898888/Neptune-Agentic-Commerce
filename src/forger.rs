use crate::{encode_digest_hex, tip5_hash_step};
use serde::{Deserialize, Serialize};
use twenty_first::prelude::{BFieldElement, Digest};
use uuid::Uuid;

/// Secret witness layout formatted specifically for `tasm/agentic_vault.tasm`
/// (`seller_claim_path` where `mode_flag = 1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TritonVaultWitness {
    /// 1 = Seller Service Claim | 0 = Buyer Time-Lock Refund
    pub mode_flag: u64,
    /// Number of consumed micropayment steps `k`
    pub step_count: usize,
    /// Terminal Tip5 preimage `H_{n-k}` as 5 Goldilocks field elements (`u64`)
    pub terminal_preimage_elements: [u64; 5],
    /// Canonical 80-char hex representation of `H_{n-k}`
    pub terminal_preimage_hex: String,
    /// Public committed session root `H_n` as 5 Goldilocks field elements
    pub public_root_elements: [u64; 5],
    /// Canonical 80-char hex representation of `H_n`
    pub public_root_hex: String,
}

/// Settlement job dispatched by the Seller Agent to a staked Triton Forger ($MTR prover).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgerSettlementBatch {
    pub batch_id: Uuid,
    pub session_id: Uuid,
    pub utxo_commitment_hex: String,
    pub total_payout_nau: u64,
    pub lockscript_target: String,
    pub witness: TritonVaultWitness,
    pub witness_verified_locally: bool,
}

/// Stateless Triton Forger batch assembler & local algebraic witness verifier.
pub struct TritonForgerBatcher;

impl TritonForgerBatcher {
    /// Verifies off-chain that applying `Tip5` permutation `step_count` times to
    /// `terminal_preimage` reproduces `public_root`, mirroring `verify_tip5_chain`
    /// in `tasm/agentic_vault.tasm`.
    pub fn verify_witness_chain(
        terminal_preimage: &Digest,
        public_root: &Digest,
        step_count: usize,
    ) -> bool {
        let mut acc = *terminal_preimage;
        for _ in 0..step_count {
            acc = tip5_hash_step(&acc);
        }
        acc == *public_root
    }

    /// Packages a closed x402-Private channel into a Triton VM `ProofCollection`
    /// settlement batch ready for `$MTR` Triton Forgers and Neptune Cash L1 broadcast.
    pub fn prepare_settlement_batch(
        session_id: Uuid,
        utxo_commitment_hex: String,
        terminal_preimage: Digest,
        public_root: Digest,
        total_steps: usize,
        remaining_steps: usize,
        total_payout_nau: u64,
    ) -> Result<ForgerSettlementBatch, String> {
        let consumed_steps = total_steps.saturating_sub(remaining_steps);
        if consumed_steps == 0 || total_payout_nau == 0 {
            return Err(
                "Cannot generate Triton Forger settlement batch for an unused channel (0 steps consumed)"
                    .to_string(),
            );
        }

        let is_valid =
            Self::verify_witness_chain(&terminal_preimage, &public_root, consumed_steps);
        if !is_valid {
            return Err(
                "Cryptographic witness mismatch: Tip5^k(H_{n-k}) != H_n".to_string(),
            );
        }

        let preimage_elems = Self::digest_to_u64_array(&terminal_preimage);
        let root_elems = Self::digest_to_u64_array(&public_root);

        let witness = TritonVaultWitness {
            mode_flag: 1, // Seller Claim Path in `tasm/agentic_vault.tasm`
            step_count: consumed_steps,
            terminal_preimage_elements: preimage_elems,
            terminal_preimage_hex: encode_digest_hex(&terminal_preimage),
            public_root_elements: root_elems,
            public_root_hex: encode_digest_hex(&public_root),
        };

        Ok(ForgerSettlementBatch {
            batch_id: Uuid::new_v4(),
            session_id,
            utxo_commitment_hex,
            total_payout_nau,
            lockscript_target: "tasm/agentic_vault.tasm::seller_claim_path".to_string(),
            witness,
            witness_verified_locally: true,
        })
    }

    fn digest_to_u64_array(digest: &Digest) -> [u64; 5] {
        let vals: [BFieldElement; 5] = digest.values();
        [
            vals[0].value(),
            vals[1].value(),
            vals[2].value(),
            vals[3].value(),
            vals[4].value(),
        ]
    }
}
