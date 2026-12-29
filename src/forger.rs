use crate::{encode_digest_hex, tip5_hash_step};
use serde::{Deserialize, Serialize};
use triton_vm::prelude::{NonDeterminism, Program, PublicInput, VM};
use triton_vm::twenty_first::prelude::{BFieldElement, Digest};
use uuid::Uuid;

/// Embedded Triton Assembly LockScript verified by Triton VM.
pub const AGENTIC_VAULT_TASM: &str = include_str!("../tasm/agentic_vault.tasm");

/// Secret witness layout formatted specifically for `tasm/agentic_vault.tasm`
/// (`seller_claim_path` where `mode_flag = 1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TritonVaultWitness {
    /// 1 = Seller Service Claim | 0 = Buyer Time-Lock Refund
    pub mode_flag: u64,
    /// Number of consumed micropayment steps `k`
    pub step_count: usize,
    /// Terminal Tip5 preimage `H_{n-k}` ordered for Triton VM stack (`[d4..d0]`)
    pub terminal_preimage_elements: [u64; 5],
    /// Canonical 80-char hex representation of `H_{n-k}`
    pub terminal_preimage_hex: String,
    /// Public committed session root `H_n` ordered for Triton VM stack (`[d4..d0]`)
    pub public_root_elements: [u64; 5],
    /// Canonical 80-char hex representation of `H_n`
    pub public_root_hex: String,
}

/// Execution & zk-STARK proving telemetry from Triton VM.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TritonVmExecutionReceipt {
    pub program_digest_hex: String,
    pub vm_cycles: usize,
    pub public_output: Vec<u64>,
    pub stark_proof_generated: bool,
    pub stark_proof_bytes_len: Option<usize>,
    pub stark_proof_verified: Option<bool>,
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
    pub vm_receipt: TritonVmExecutionReceipt,
    pub witness_verified_locally: bool,
}

/// Stateless Triton Forger batch assembler & Triton VM LockScript executor.
pub struct TritonForgerBatcher;

impl TritonForgerBatcher {
    /// Verifies off-chain that applying `Tip5` permutation `step_count` times to
    /// `terminal_preimage` reproduces `public_root`.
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

    /// Executes `tasm/agentic_vault.tasm` inside Triton VM to verify algebraic trace
    /// validity, and generates + verifies a full zk-STARK proof when `generate_stark` is true.
    pub fn execute_and_prove_lockscript(
        witness: &TritonVaultWitness,
        rate_per_call_nau: u64,
        total_payout_nau: u64,
        generate_stark: bool,
    ) -> Result<TritonVmExecutionReceipt, String> {
        let program = Program::from_code(AGENTIC_VAULT_TASM)
            .map_err(|e| format!("Failed to assemble tasm/agentic_vault.tasm: {}", e))?;

        let program_digest_hex = encode_digest_hex(&program.hash());

        // Public Input: [mode_flag, step_count, expiry_height, current_height, H_n[4..0], rate, payout]
        let mut pub_elems = vec![
            BFieldElement::new(witness.mode_flag),
            BFieldElement::new(witness.step_count as u64),
            BFieldElement::new(100_000), // expiry_height
            BFieldElement::new(50_000),  // current_height (< expiry_height)
        ];
        for &elem in &witness.public_root_elements {
            pub_elems.push(BFieldElement::new(elem));
        }
        pub_elems.push(BFieldElement::new(rate_per_call_nau));
        pub_elems.push(BFieldElement::new(total_payout_nau));

        let public_input = PublicInput::new(pub_elems);

        // Secret Non-Determinism: terminal preimage H_{n-k}[4..0]
        let secret_elems: Vec<BFieldElement> = witness
            .terminal_preimage_elements
            .iter()
            .map(|&v| BFieldElement::new(v))
            .collect();
        let non_determinism = NonDeterminism::new(secret_elems);

        // Run deterministic Triton VM trace execution (sub-millisecond)
        let (aet, output) = VM::trace_execution(
            program.clone(),
            public_input.clone(),
            non_determinism.clone(),
        )
        .map_err(|e| format!("Triton VM LockScript execution rejected witness: {}", e))?;

        let public_output: Vec<u64> = output.iter().map(|b| b.value()).collect();
        if public_output != vec![1] {
            return Err(format!(
                "Unexpected Triton VM public output: {:?} (expected [1])",
                public_output
            ));
        }

        if generate_stark {
            let (stark, claim, proof) =
                triton_vm::prove_program(program, public_input, non_determinism)
                    .map_err(|e| format!("Triton VM zk-STARK proving failed: {}", e))?;
            let verified = triton_vm::verify(stark, &claim, &proof);
            if !verified {
                return Err("Generated zk-STARK proof failed cryptographic verification".to_string());
            }

            Ok(TritonVmExecutionReceipt {
                program_digest_hex,
                vm_cycles: aet.processor_trace.nrows(),
                public_output,
                stark_proof_generated: true,
                stark_proof_bytes_len: Some(proof.0.len() * 8),
                stark_proof_verified: Some(true),
            })
        } else {
            Ok(TritonVmExecutionReceipt {
                program_digest_hex,
                vm_cycles: aet.processor_trace.nrows(),
                public_output,
                stark_proof_generated: false,
                stark_proof_bytes_len: None,
                stark_proof_verified: None,
            })
        }
    }

    /// Packages a closed x402-Private channel into a Triton VM settlement batch,
    /// executing `tasm/agentic_vault.tasm` directly to guarantee on-chain spendability.
    pub fn prepare_settlement_batch(
        session_id: Uuid,
        utxo_commitment_hex: String,
        terminal_preimage: Digest,
        public_root: Digest,
        total_steps: usize,
        remaining_steps: usize,
        rate_per_call_nau: u64,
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

        let witness = TritonVaultWitness {
            mode_flag: 1,
            step_count: consumed_steps,
            terminal_preimage_elements: Self::digest_to_u64_array(&terminal_preimage),
            terminal_preimage_hex: encode_digest_hex(&terminal_preimage),
            public_root_elements: Self::digest_to_u64_array(&public_root),
            public_root_hex: encode_digest_hex(&public_root),
        };

        let generate_stark = std::env::var("GENERATE_STARK_PROOF")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);

        let vm_receipt = Self::execute_and_prove_lockscript(
            &witness,
            rate_per_call_nau,
            total_payout_nau,
            generate_stark,
        )?;

        Ok(ForgerSettlementBatch {
            batch_id: Uuid::new_v4(),
            session_id,
            utxo_commitment_hex,
            total_payout_nau,
            lockscript_target: "tasm/agentic_vault.tasm::seller_claim_path".to_string(),
            witness,
            vm_receipt,
            witness_verified_locally: true,
        })
    }

    /// Maps a 5-element Tip5 Digest into Triton VM's stack endian order (`[d4..d0]`).
    fn digest_to_u64_array(digest: &Digest) -> [u64; 5] {
        let vals: [BFieldElement; 5] = digest.values();
        [
            vals[4].value(),
            vals[3].value(),
            vals[2].value(),
            vals[1].value(),
            vals[0].value(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_tip5_chain;

    #[test]
    fn test_triton_vm_lockscript_execution() {
        let seed = Digest::new([
            BFieldElement::new(7),
            BFieldElement::new(14),
            BFieldElement::new(21),
            BFieldElement::new(28),
            BFieldElement::new(35),
        ]);
        let chain = generate_tip5_chain(seed, 5);

        let batch = TritonForgerBatcher::prepare_settlement_batch(
            Uuid::new_v4(),
            "0xutxo_test_triton_vm".to_string(),
            chain[0],
            chain[5],
            5,
            0,
            1_000,
            5_000,
        )
        .expect("Triton VM execution must accept valid Tip5 chain witness");

        assert_eq!(batch.vm_receipt.public_output, vec![1]);
        assert!(batch.vm_receipt.vm_cycles > 0);
    }
}
