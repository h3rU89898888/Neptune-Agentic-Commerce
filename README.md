# Neptune Agentic Commerce (`x402-Private`)

[![Rust CI](https://github.com)](https://github.com)
[![License: Apache 2.0](https://shields.io)](https://opensource.org)
[![Protocol](https://shields.io)](#architecture--protocol-flow)
[![Cryptography](https://shields.io)](#whats-new-in-v020)
[![Base Layer](https://shields.io)](https://neptune.cash)
[![Infrastructure](https://shields.io)](#repository-structure)

**Decentralized, sub-millisecond, post-quantum payment infrastructure for autonomous AI agents—built natively on [Neptune Cash](https://neptune.cash) (`$NPT`) and the `$MTR` Mutator Infrastructure Network.**

---

## Overview

Autonomous AI agents executing thousands of rapid API requests, model inference calls, and tool executions cannot wait 10+ minutes for Layer-1 block confirmations or expose commercial workflows on transparent public ledgers.

**Neptune Agentic Commerce (`x402-Private`)** extends the HTTP `402 Payment Required` standard with **post-quantum Tip5 algebraic hash-chain micropayment channels** backed by **Triton VM `zk-STARK` LockScripts**:

* **Sub-Millisecond Verification (`< 0.01 ms`):** Off-chain micropayments verify in RAM via a single native **Tip5** permutation (`Tip5(H_{n-k}) == H_{n-k+1}`), eliminating per-request consensus latency and L1 fees.
* **Post-Quantum Native Cryptography:** Powered directly by Neptune Crypto's `twenty-first` library over the 64-bit Goldilocks prime field (`5 x BFieldElement` `Digest`).
* **Strict Privacy & Anti-Tracking:** Zero wallet addresses, zero plaintext amounts, and zero transaction graphs are published on-chain. Only a single succinct recursive `zk-STARK` proof settles the final channel state.
* **Decentralized `$MTR` Infrastructure:** **Mutator Sentinels** verify UTXO deposit existence (`utxoindex_wasMined`) at channel open, while **Triton Forgers** generate recursive `ProofCollection` batches upon channel closure (`POST /v1/session/close`).

---

## What's New in `v0.2.0`

* **Native Post-Quantum `Tip5` Engine (`twenty-first`):** Replaced Phase 1 placeholder hashing with 40-byte (5-element Goldilocks field) `Tip5` hash chains (`generate_tip5_chain` & `verify_tip5_preimage`).
* **Mutator Sentinel JSON-RPC Client (`src/sentinel.rs`):** Queries Neptune Cash `--utxo-index` nodes via `utxoindex_wasMined` (with automatic local fallback mode for offline development).
* **Triton Forger Proof Batcher (`src/forger.rs`):** Assembles and cryptographically validates terminal `TritonVaultWitness` payloads (`mode_flag = 1`, `step_count`, `H_{n-k}`, `H_n`) ready for `tasm/agentic_vault.tasm` proving.
* **Automated End-to-End CI Suite (`tests/e2e_channel.rs`):** Full HTTP integration tests verifying `402` challenges, sequential `Tip5` streaming, anti-replay rejection, unmined UTXO rejection, and session closure batching.

---

## Repository Structure

```text
Neptune-Agentic-Commerce/
├── Cargo.toml                 # Crate manifest (axum, tokio, twenty-first Tip5, reqwest)
├── README.md                  # Project overview, protocol spec, and quickstart (v0.2.0)
├── WHITEPAPER.md              # Formal cryptographic & economic specification
├── LICENSE                    # Apache 2.0 License
├── .github/workflows/rust.yml # Automated GitHub Actions Rust CI (build + e2e tests)
├── src/
│   ├── lib.rs                 # Core x402-Private state machine, Tip5 chain & HTTP router
│   ├── sentinel.rs            # Mutator Sentinel JSON-RPC client (`utxoindex_wasMined`)
│   ├── forger.rs              # Triton Forger zk-STARK witness batcher (`POST /v1/session/close`)
│   └── bin/
│       ├── seller.rs          # Merchant AI Inference Server (`HTTP 402` + `Tip5` verifier)
│       └── buyer.rs           # Autonomous Buyer Agent (Tip5 chain generator & streamer)
├── tasm/
│   └── agentic_vault.tasm     # Triton VM LockScript enforcing Tip5 hash-chain & timelock refund
└── tests/
    └── e2e_channel.rs         # Automated end-to-end HTTP 402, anti-replay & settlement tests
