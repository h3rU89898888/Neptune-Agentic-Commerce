# Neptune Agentic Commerce (`x402-Private`)

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)
[![Protocol](https://img.shields.io/badge/Protocol-x402--Private-purple.svg)](#protocol-specification)
[![Base Layer](https://img.shields.io/badge/Base_Layer-Neptune_Cash_($NPT)-teal.svg)](https://neptune.cash)
[![Security](https://img.shields.io/badge/Security-Post--Quantum_zk--STARK-brightgreen.svg)](#three-tier-decentralized-architecture)

**Decentralized, Sub-Millisecond, Quantum-Resistant Payment Infrastructure for Autonomous AI Agents on Neptune Cash.**

Neptune Agentic Commerce combines the post-quantum, zero-knowledge privacy of **Neptune Cash (`$NPT`)** with the decentralized last-mile infrastructure of the **Mutator Infrastructure Program (`$MTR`)**. By decoupling high-frequency off-chain metering from Layer-1 zk-STARK settlement, it enables autonomous AI swarms to purchase datasets, API endpoints, and GPU compute at **< 0.01 ms** per request without exposing supply-chain metadata to adversarial AI surveillance.

---

## Table of Contents
- [The Problem: AI Surveillance & Transparent Ledger Risks](#the-problem-ai-surveillance--transparent-ledger-risks)
- [How It Compares to Existing Agentic Payment Rails](#how-it-compares-to-existing-agentic-payment-rails)
- [Three-Tier Decentralized Architecture](#three-tier-decentralized-architecture)
- [End-to-End Transaction Lifecycle](#end-to-end-transaction-lifecycle)
- [Repository Structure](#repository-structure)
- [Quickstart: Running the Rust Proof-of-Concept](#quickstart-running-the-rust-proof-of-concept)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

---

## The Problem: AI Surveillance & Transparent Ledger Risks

As autonomous AI agents become primary economic actors in 2028–2029, settling machine-to-machine (M2M) micropayments on transparent blockchains or centralized facilitators introduces four critical vulnerabilities:

1. **Adversarial AI Supply-Chain Surveillance:** Public ledgers expose wallet graphs, allowing competitor AI models to cluster transactions and reverse-engineer proprietary R&D pipelines, data dependencies, and trading strategies.
2. **Autonomous MEV & Front-Running:** High-speed AI bots monitoring public mempools can predict agent intent and execute front-running or sandwich attacks in milliseconds.
3. **Client-Side STARK Proving Latency:** Generating a client-side `ProofCollection` in Triton VM requires significant RAM and seconds of compute—making per-request on-chain settlement impossible for lightweight edge AI agents.
4. **Quantum Vulnerability & Custodial Censorship:** Legacy `x402` facilitators rely on elliptic-curve cryptography (ECDSA/Ed25519) vulnerable to quantum decryption, while centralized Chaumian mints introduce single points of failure.

---

## How It Compares to Existing Agentic Payment Rails

| Dimension | Hedera Agent Accounts | Algorand / Base (`x402`) | **Neptune Agentic Commerce** |
| :--- | :--- | :--- | :--- |
| **Transaction Privacy** | Public ledger; full audit trail on HCS | Transparent on-chain USDC/ALGO transfers | **Full Zero-Knowledge** (*Mutator Set* + hash-chains) |
| **Execution Latency** | ~2–3 seconds per request (on-chain EVM) | ~1–3 seconds via stateless facilitators | **< 0.01 ms** per API call (off-chain P2P Tip5 chain) |
| **Custody & Guardrails** | Smart contract spend limits & allowlists | Facilitator or session token allowances | **100% Non-Custodial** UTXO vault + auto-refund |
| **Quantum Resistance** | ECDSA / Ed25519 (Quantum-vulnerable) | Ed25519 / ECDSA (Quantum-vulnerable) | **Pure Post-Quantum** (zk-STARKs & Tip5 hashing) |
| **Primary Use Case** | Regulated corporate compliance & audit | Open web micropayments & public APIs | Confidential R&D, anti-MEV bots, & sovereign AI |

---

## Three-Tier Decentralized Architecture

Neptune Agentic Commerce eliminates centralized mints by separating sub-millisecond off-chain execution from post-quantum Layer-1 finality across three layers:

```mermaid
flowchart TB
    subgraph L3["LAYER 3: HIGH-FREQUENCY EXECUTION (< 0.01 ms | Millions TPS)"]
        direction LR
        P["x402-Private HTTP Protocol & Non-Custodial Tip5 Algebraic Hash-Chain Channels<br/><i>Peer-to-peer sub-millisecond micropayments per API call or inference without central Mints</i>"]
    end

    subgraph L2["LAYER 2: LAST-MILE INFRASTRUCTURE ($MTR Mutator Infrastructure Program)"]
        direction LR
        S["<b>Mutator Sentinels</b><br/>(--utxo-index RPC Nodes)<br/><i>Verify UTXO deposits & sync Mutator Set proofs</i>"]
        F["<b>Triton Forgers</b><br/>(Delegated zk-STARK Provers)<br/><i>Batch-aggregate 10,000:1 receipts in Triton VM</i>"]
    end

    subgraph L1["LAYER 1: SOVEREIGN POST-QUANTUM SETTLEMENT ($NPT Base Layer)"]
        direction LR
        N["Neptune Cash Mutator Set  |  Triton VM LockScripts  |  Native Composers (SingleProof)<br/><i>Budget-capped UTXO vaults (Service Claim + Time-Locked Auto-Refund) & full unlinkability</i>"]
    end

    L3 <--> L2
    L2 <--> L1
```

* **Layer 3 (`x402-Private` & Tip5 Hash-Chains):** The Buyer Agent generates a local algebraic hash chain $H_n = \text{Tip5}^n(\text{seed})$ and streams sequential pre-images ($H_{n-1}, H_{n-2}, \dots$) in HTTP headers. The Seller Agent validates each step in RAM in **< 0.01 ms**.
* **Layer 2 (`$MTR` Mutator Infrastructure Program):**
  * **Mutator Sentinels:** Staked `--utxo-index` RPC nodes that confirm on-chain deposit status (`utxoindex_wasMined`) and refresh AOCL/SWBF membership proofs for stateless AI agents.
  * **Triton Forgers:** High-memory STARK prover workers that compress thousands of off-chain hash-chain steps into a single `ProofCollection` inside Triton VM at session closure.
* **Layer 1 (Neptune Cash `$NPT`):** Funds are held in a non-custodial, budget-capped UTXO governed by a dual-path Triton Assembly (`TASM`) LockScript, settled into a block-level `SingleProof` by native Neptune Composers.

---

## End-to-End Transaction Lifecycle

```mermaid
sequenceDiagram
    autonumber
    participant B as Buyer Agent<br/>(AI Consumer)
    participant MS as Mutator Sentinel<br/>(--utxo-index RPC)
    participant S as Seller Agent<br/>(API / GPU Provider)
    participant L1 as Triton Forger &<br/>Neptune L1 ($NPT)

    B->>L1: Lock Budget-Capped $NPT Vault (LockScript: Claim OR Time-Lock Refund)
    B->>S: Open x402-Private Session: Send UTXO Commitment + Root H_n = Tip5^n(seed)
    S->>MS: Verify UTXO Mined Status & AOCL/SWBF Proof (utxoindex_wasMined)
    MS-->>S: Confirmed Unspent & Valid

    rect rgb(235, 245, 255)
        Note over B,S: Sub-Millisecond Service Loop (< 0.01 ms per call | Zero On-Chain Latency)
        loop Every API / Inference Request (k = 1..N)
            B->>S: POST /v1/inference + Header X-Neptune-Preimage: H_(n-k)
            S-->>B: Verify Tip5(H_(n-k)) == H_(n-k+1) -> Return AI Payload
        end
    end

    S->>L1: Close Session: Triton Forger proves Tip5^k(H_(n-k)) == H_n (ProofCollection)
    L1-->>S: Composer merges SingleProof -> Shielded $NPT Payout & $MTR Fee Split
```

---

## Repository Structure

```text
neptune-agentic-commerce/
├── Cargo.toml                  # Rust workspace dependencies (axum, reqwest, dashmap, blake3)
├── LICENSE                     # Apache 2.0 License
├── README.md                   # Project overview, diagrams, and quickstart guide
├── WHITEPAPER.md               # Full Neptune Agentic Commerce & $MTR Ecosystem White Paper
├── src/
│   ├── lib.rs                  # Hash-chain primitives & x402-Private protocol structs
│   └── bin/
│       ├── seller.rs           # Seller Agent HTTP server (402 challenge & < 0.01 ms verifier)
│       └── buyer.rs            # Buyer Agent HTTP client (hash-chain generator & streamer)
└── tasm/
    └── agentic_vault.tasm      # Triton VM LockScript (Dual-Path Claim & Time-Lock Refund)
```

---

## Quickstart: Running the Rust Proof-of-Concept

### Prerequisites
* [Rust & Cargo](https://rustup.rs) (1.75+ recommended)

### 1. Clone the Repository
```bash
git clone https://github.com/<your-username>/neptune-agentic-commerce.git
cd neptune-agentic-commerce
```

### 2. Start the Seller Agent (Terminal 1)
Launches the `x402-Private` API server on `http://127.0.0.1:8080`:
```bash
cargo run --bin seller
```

### 3. Run the Buyer Agent Simulation (Terminal 2)
Simulates receiving an `HTTP 402 Payment Required` challenge, initializing a hash-chain session, and streaming sequential pre-images with sub-millisecond verification:
```bash
cargo run --bin buyer
```

---

## Roadmap

- [x] **Phase 1 — Protocol Specification & PoC:** `x402-Private` HTTP header spec, Triton Assembly (`TASM`) dual-path LockScript, and local Rust client/server prototype.
- [ ] **Phase 2 — Native Tip5 & RPC Integration:** Replace prototype `blake3` hashing with `twenty-first::math::tip5::Tip5` and connect `seller.rs` directly to live **Mutator Sentinel** JSON-RPC endpoints (`utxoindex_wasMined`).
- [ ] **Phase 3 — Triton Forger Batch Settlement:** Build the worker bridge to delegate `agentic_vault.tasm` witness execution to staked **Triton Forgers** for `ProofCollection` generation.
- [ ] **Phase 4 — Agent Framework SDKs:** Release plug-and-play adapters for Model Context Protocol (MCP), LangChain, and autonomous Rust/Python agent swarms.

---

## Contributing

Contributions are welcome! We are actively looking for developers experienced in **Rust**, **Triton Assembly (TASM)**, **zk-STARKs**, and **AI Agent Tooling (MCP/LangChain)**.

1. Fork the repository and create a feature branch (`git checkout -b feat/tip5-integration`).
2. Commit your changes and ensure `cargo check` and `cargo test` pass.
3. Open a Pull Request describing your changes.

---

## License

This project is licensed under the **Apache License 2.0** — see the [LICENSE](LICENSE) file for details.

> **Disclaimer:** *This repository provides open-source technical specifications and reference implementations for decentralized machine-to-machine payment infrastructure on Neptune Cash. References to `$NPT` and `$MTR` describe functional protocol roles and do not constitute financial advice or an offer of securities.*
