# Neptune Agentic Commerce (`x402-Private`)

[![License: Apache 2.0](https://shields.io)](https://opensource.org)
[![Protocol](https://shields.io)](#protocol-specification)
[![Base Layer](https://shields.io)](https://neptune.cash)
[![Security](https://shields.io)](#architecture)

**Decentralized, Sub-Millisecond, Quantum-Resistant Payment Infrastructure for Autonomous AI Agents on Neptune Cash.**

Neptune Agentic Commerce combines the post-quantum, zero-knowledge privacy of **Neptune Cash (`$NPT`)** with the decentralized last-mile infrastructure of the **Mutator Infrastructure Program (`$MRT`)**. By decoupling high-frequency off-chain metering from Layer-1 zk-STARK settlement, it enables autonomous AI swarms to purchase datasets, API endpoints, and GPU compute at **< 0.01 ms** per request without exposing supply-chain metadata to adversarial AI surveillance.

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

    subgraph L2["LAYER 2: LAST-MILE INFRASTRUCTURE ($MRT Mutator Infrastructure Program)"]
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
