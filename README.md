# Neptune Agentic Commerce (`x402-Private`)

[![Rust CI](https://github.com)](https://github.com)
[![License: Apache 2.0](https://shields.io)](https://opensource.org)
[![Protocol](https://shields.io)](#architecture--protocol-flow)
[![Cryptography](https://shields.io)](#whats-new-in-v030)
[![Prover](https://shields.io)](#whats-new-in-v030)
[![Base Layer](https://shields.io)](https://neptune.cash)
[![Infrastructure](https://shields.io)](#repository-structure)

**Decentralized, sub-millisecond, post-quantum payment infrastructure for autonomous AI agents—built natively on [Neptune Cash](https://neptune.cash) (`$NPT`) and the `$MTR` Mutator Infrastructure Network.**

---

## Overview

Autonomous AI agents executing thousands of rapid API requests, model inference calls, and tool executions cannot wait 10+ minutes for Layer-1 block confirmations or expose commercial workflows on transparent public ledgers.

**Neptune Agentic Commerce (`x402-Private`)** extends the HTTP `402 Payment Required` standard with **post-quantum Tip5 algebraic hash-chain micropayment channels** backed by **Triton VM `v9.1` `zk-STARK` LockScripts**:

* **Sub-Millisecond Verification (`< 0.01 ms`):** Off-chain micropayments verify in RAM via a single native **Tip5** permutation (`Tip5(H_{n-k}) == H_{n-k+1}`), eliminating per-request consensus latency and L1 fees.
* **Post-Quantum Native Cryptography:** Powered directly by Neptune Crypto's `twenty-first` library (re-exported via `triton-vm v9.1`) over the 64-bit Goldilocks prime field (`5 x BFieldElement` `Digest`).
* **Strict Privacy & Anti-Tracking:** Zero wallet addresses, zero plaintext amounts, and zero transaction graphs are published on-chain. Only a single succinct recursive `zk-STARK` proof settles the final channel state.
* **Decentralized `$MTR` Infrastructure & L1 Settlement:** **Mutator Sentinels** verify UTXO deposit existence (`utxoindex_wasMined`) at channel open, **Triton Forgers** execute and prove `tasm/agentic_vault.tasm` in `triton-vm v9.1`, and `NeptuneL1Broadcaster` dispatches proven settlements to Neptune Cash L1.

---

## What's New in `v0.3.0`

* **Live `triton-vm v9.1` Execution & `zk-STARK` Proving (`src/forger.rs`):** Directly assembles and executes `tasm/agentic_vault.tasm` (`VM::trace_execution`) on every channel closure, with optional full `zk-STARK` proof generation and verification (`triton_vm::prove_program` + `triton_vm::verify`) via `GENERATE_STARK_PROOF=true`.
* **Neptune Cash L1 Settlement Broadcaster (`src/broadcaster.rs`):** Submits verified `ForgerSettlementBatch` payloads to Neptune Cash nodes via JSON-RPC (`wallet_submitProvenLockScriptSettlement`), with automatic local staging fallback (`NEPTUNE_NODE_FALLBACK=true`) for offline development.
* **Triton VM Stack Endianness Alignment:** Standardized `[d4..d0]` Goldilocks element mapping between `twenty-first` `Digest` values and Triton VM `read_io 5` / `divine 5` / `hash` stack conventions.
* **Complete 4-Phase CI Verification (`tests/e2e_channel.rs`):** Automated GitHub Actions Rust CI verifying `HTTP 402` challenges, sequential `Tip5` streaming, anti-replay rejection, unmined UTXO rejection, and Triton VM LockScript execution.

---

## Repository Structure

```text
Neptune-Agentic-Commerce/
├── Cargo.toml                 # Crate manifest (axum, tokio, triton-vm 9.1, reqwest)
├── README.md                  # Project overview, protocol spec, and quickstart (v0.3.0)
├── WHITEPAPER.md              # Formal cryptographic, Triton VM & security specification (v0.3.0)
├── LICENSE                    # Apache 2.0 License
├── .github/workflows/rust.yml # Automated GitHub Actions Rust CI (build + e2e tests)
├── src/
│   ├── lib.rs                 # Core x402-Private state machine, Tip5 chain & HTTP router
│   ├── sentinel.rs            # Mutator Sentinel JSON-RPC client (`utxoindex_wasMined`)
│   ├── forger.rs              # Triton VM v9.1 LockScript executor & zk-STARK witness batcher
│   ├── broadcaster.rs         # Neptune Cash L1 settlement JSON-RPC broadcaster
│   └── bin/
│       ├── seller.rs          # Merchant AI Inference Server (`HTTP 402` + `Tip5` verifier)
│       └── buyer.rs           # Autonomous Buyer Agent (Tip5 chain generator & streamer)
├── tasm/
│   └── agentic_vault.tasm     # Triton VM v9.1 LockScript enforcing Tip5 hash-chain & timelock refund
└── tests/
    └── e2e_channel.rs         # Automated end-to-end HTTP 402, anti-replay & Triton VM tests
