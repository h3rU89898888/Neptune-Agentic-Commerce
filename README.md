# Neptune Agentic Commerce (`x402-Private`)

[![Rust CI](https://github.com/h3rU89898888/Neptune-Agentic-Commerce/actions/workflows/rust.yml/badge.svg)](https://github.com/h3rU89898888/Neptune-Agentic-Commerce/actions/workflows/rust.yml)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)
[![Protocol](https://img.shields.io/badge/Protocol-x402--Private%2F1.0-emerald.svg)](#architecture--protocol-flow)
[![Cryptography](https://img.shields.io/badge/Hash-Post--Quantum_Tip5_(Goldilocks)-purple.svg)](#whats-new-in-v020)
[![Base Layer](https://img.shields.io/badge/Settlement-Neptune_Cash_($NPT)-indigo.svg)](https://neptune.cash)
[![Infrastructure](https://img.shields.io/badge/Provers_%26_Sentinels-$MTR-orange.svg)](#repository-structure)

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
```

---

## Architecture & Protocol Flow

```text
+-------------------+                                    +--------------------+
|    Buyer Agent    |                                    |    Seller Agent    |
|  (Autonomous AI)  |                                    | (Inference Server) |
+---------+---------+                                    +---------+----------+
          |                                                        |
          |  1. POST /v1/inference (unauthenticated)               |
          |------------------------------------------------------->|
          |  2. HTTP 402 Payment Required (Tip5 Challenge)         |
          |<-------------------------------------------------------|
          |                                                        |
          |  3. Generate Tip5 chain H_0 .. H_n (40-byte Digests)   |
          |     Lock UTXO on Neptune L1 with agentic_vault.tasm    |
          |                                                        |
          |  4. POST /v1/session/open (UTXO commitment + Root H_n) |
          |------------------------------------------------------->|
          |                         +----------------------------->| (Mutator Sentinel RPC:
          |                         |  utxoindex_wasMined == true  |  $MTR UTXO Indexer)
          |  5. 200 OK (session_id + SentinelReport)               |
          |<-------------------------------------------------------|
          |                                                        |
          |  6. Stream Calls: X-Neptune-Preimage: H_{n-1}, H_{n-2} |
          |=======================================================>| (< 0.01 ms RAM check)
          |  7. Instant Encrypted AI Inference Responses           |
          |<=======================================================|
          |                                                        |
          |  8. POST /v1/session/close (session_id)                |
          |------------------------------------------------------->|
          |  9. ForgerSettlementBatch (TritonVaultWitness ready)   |
          |<-------------------------------------------------------|
          |                                                        |
          |          [ Triton Forgers ($MTR Provers) ]             |
          |  Prove tasm/agentic_vault.tasm -> Settle on Neptune L1 |
+---------+--------------------------------------------------------+----------+
```

### Custom HTTP Headers (`x402-Private/1.0`)

| Header | Format | Description |
| :--- | :--- | :--- |
| `X-Neptune-Session-Id` | UUID v4 | Active off-chain payment channel identifier |
| `X-Neptune-Preimage` | 80-char Hex (40 bytes) | Current 5-element Goldilocks `Tip5` preimage `H_{n-k}` |
| `X-Neptune-Step-Index` | Integer (Optional) | Monotonic step counter for client telemetry |

---

## Quickstart

### Prerequisites
* **Rust Toolchain** (`1.78+` stable) via [rustup.rs](https://rustup.rs)

### 1. Clone & Run Automated Tests
```bash
git clone https://github.com/h3rU89898888/Neptune-Agentic-Commerce.git
cd Neptune-Agentic-Commerce
cargo test --verbose
```

### 2. Start the Seller Agent (Terminal 1)
By default, `MutatorSentinelClient` uses local fallback mode so you can test immediately without a synced node. To connect to a live Neptune Cash `--utxo-index` node:
```bash
# Local PoC mode (fallback enabled):
cargo run --bin seller

# Production / Testnet mode connected to a live Mutator Sentinel node:
NEPTUNE_SENTINEL_RPC_URL="http://127.0.0.1:9799" NEPTUNE_SENTINEL_FALLBACK="false" cargo run --bin seller
```

### 3. Run the Autonomous Buyer Agent (Terminal 2)
```bash
cargo run --bin buyer
```
The Buyer Agent will probe `POST /v1/inference`, receive the `HTTP 402` challenge, generate a 10-step post-quantum `Tip5` hash chain, open a session, stream 5 sub-millisecond micropayments, and close the session to inspect the generated `ForgerSettlementBatch`.

---

## Roadmap

* [x] **Phase 1 — Core Protocol & TASM LockScript:** HTTP `402` state machine, dual-path `tasm/agentic_vault.tasm`, and whitepaper specification.
* [x] **Phase 2 — Native Post-Quantum `Tip5` & E2E CI:** Integration of `twenty-first` Goldilocks `Tip5` digests and automated end-to-end anti-replay tests.
* [x] **Phase 3 — `$MTR` Sentinel & Triton Forger Modules:** Live `utxoindex_wasMined` RPC client (`src/sentinel.rs`) and `TritonVaultWitness` batch assembler (`src/forger.rs`).
* [ ] **Phase 4 — Triton VM Prover Execution & Testnet Broadcast:** Direct `triton-vm` crate execution of `tasm/agentic_vault.tasm` and live Neptune Cash testnet transaction broadcast.

---

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
