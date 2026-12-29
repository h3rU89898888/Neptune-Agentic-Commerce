# Neptune Agentic Commerce (`x402-Private`): Post-Quantum Off-Chain Micropayment Infrastructure for Autonomous AI Agents

**Version:** `0.2.0`  
**Protocol Standard:** `x402-Private/1.0`  
**Base Settlement Layer:** Neptune Cash (`$NPT`)  
**Decentralized Infrastructure Layer:** The Mutator Network (`$MTR`)  
**Proving Virtual Machine:** Triton VM (`zk-STARK` / Goldilocks Prime Field)  

---

## Abstract

As autonomous AI agents evolve into primary economic actors—executing thousands of rapid API calls, inference queries, multi-agent tool delegations, and real-time data purchases—legacy payment rails become critical bottlenecks. Layer-1 blockchains suffer from multi-minute confirmation latencies and prohibitive per-transaction fees, while transparent account-based networks expose proprietary agent strategies, vendor relationships, and commercial volume to public surveillance and front-running.

**Neptune Agentic Commerce (`x402-Private`)** introduces a decentralized, sub-millisecond, post-quantum payment protocol that extends the HTTP `402 Payment Required` standard with **algebraic Tip5 hash-chain micropayment channels** enforced by **Triton VM `zk-STARK` LockScripts** on [Neptune Cash](https://neptune.cash). By decoupling high-frequency off-chain state transitions (`< 0.01 ms` verification in RAM) from succinct recursive Layer-1 settlement, `x402-Private` enables trustless machine-to-machine commerce with complete cryptographic privacy and zero smart-contract governance risk.

---

## 1. Design Principles & Motivation

1. **Sub-Millisecond Latency (`< 0.01 ms` per Call):** Autonomous agent workflows require streaming micropayments per token, inference call, or query without waiting for Layer-1 block finality.
2. **Post-Quantum Cryptographic Security:** Rather than relying on elliptic-curve signatures (ECDSA/EdDSA) vulnerable to Shor's algorithm, `x402-Private` uses **Tip5** algebraic permutations over the 64-bit Goldilocks prime field ($p = 2^{64} - 2^{32} + 1$) and recursive **zk-STARKs**.
3. **Zero On-Chain Commercial Graph:** Neptune Cash is a privacy-first UTXO protocol. Neither Buyer nor Seller wallet addresses, payment frequencies, nor commercial volumes appear on the public ledger.
4. **Pure LockScript Determinism (No Privileged Admin):** Neptune Cash enforces arbitrary spending conditions via stateless **Triton VM LockScripts** (`tasm/agentic_vault.tasm`). There are no upgradable proxy contracts, multisig operators, or centralized sequencers capable of freezing user funds.

---

## 2. Cryptographic Architecture (`v0.2.0` Native `Tip5`)

### 2.1 Goldilocks Field & `Tip5` Digest Representation

In `v0.2.0`, `x402-Private` implements native **Tip5** primitives via Neptune Crypto's `twenty-first` library:

* **Field Element (`BFieldElement`):** Elements in $\mathbb{F}_p$ where $p = 2^{64} - 2^{32} + 1$.
* **Digest (`Digest`):** A 5-tuple of Goldilocks field elements $[e_0, e_1, e_2, e_3, e_4] \in \mathbb{F}_p^5$, serialized canonically as 40 bytes (80 hexadecimal characters) in little-endian byte order.
* **Hash Step Function:** Each step in the payment chain applies the algebraic Tip5 sponge permutation:
  $$H_{i+1} = 	ext{Tip5::hash\_pair}(H_i, \mathbf{0}_5)$$

### 2.2 Algebraic Hash-Chain Construction

To establish a payment channel of capacity $n$ calls at rate $r$ `nau` per call (total locked budget $B = n \cdot r$):

1. **Seed Generation:** The Buyer Agent samples a cryptographically random 5-element seed $H_0 \in \mathbb{F}_p^5$.
2. **Forward Commitment:** The Buyer computes the chain $H_0 
ightarrow H_1 
ightarrow \dots 
ightarrow H_n$, where $H_n = 	ext{Tip5}^n(H_0)$ serves as the public session root digest.
3. **UTXO Vault Lock:** The Buyer locks $B$ `nau` of `$NPT` in a Neptune Cash UTXO governed by `tasm/agentic_vault.tasm`, committing to $H_n$, the Seller's recipient digest, the unit rate $r$, and a refund block-height timeout $T_{	ext{expiry}}$.
4. **Reverse Preimage Streaming:** For call $k \in \{1, 2, \dots, n\}$, the Buyer transmits $H_{n-k}$ inside the `X-Neptune-Preimage` HTTP header. The Seller verifies in $O(1)$ RAM time:
   $$	ext{Tip5}(H_{n-k}) \stackrel{?}{=} H_{n-k+1}$$
   Because `Tip5` is preimage-resistant, revealing $H_{n-k}$ authorizes cumulative payment for exactly $k$ calls while keeping $H_{n-k-1} \dots H_0$ strictly secret.

---

## 3. Dual-Path Triton VM LockScript (`tasm/agentic_vault.tasm`)

Neptune Cash UTXOs enforce spending validity through **Triton Assembly (TASM)** programs proven off-chain and verified succinctly on Layer 1. The `agentic_vault.tasm` LockScript enforces two mutually exclusive execution paths controlled by `mode_flag` in the prover's secret witness:

### Path A: Seller Service Claim (`mode_flag = 1`)
* **Secret Witness Inputs:** `mode_flag = 1`, consumed step count $k \in [1, n]$, and terminal preimage $H_{n-k} \in \mathbb{F}_p^5$.
* **Verification Logic:**
  1. Executes a bounded loop applying `Tip5` exactly $k$ times starting from $H_{n-k}$.
  2. Asserts that the resulting digest equals the UTXO's committed root $H_n$.
  3. Enforces output conservation: exactly $k \cdot r$ `nau` is routed to the Seller's shielded commitment, and any unspent remainder $(n - k) \cdot r$ `nau` is returned to the Buyer's shielded change commitment.

### Path B: Buyer Time-Lock Refund (`mode_flag = 0`)
* **Secret Witness Inputs:** `mode_flag = 0` and Buyer spending authorization secret.
* **Verification Logic:**
  1. Asserts that the current Neptune Cash block height satisfies $h_{	ext{current}} \ge T_{	ext{expiry}}$.
  2. Allows the Buyer to reclaim 100% of unspent locked `$NPT` if the Seller goes offline or refuses service, guaranteeing non-custodial liveness.

---

## 4. Decentralized `$MTR` Infrastructure Network

To ensure sub-millisecond responsiveness without requiring every AI merchant to run a full archival node or heavy STARK proving cluster, `x402-Private` integrates two specialized roles powered by **The Mutator (`$MTR`)** coordination network:

### 4.1 Mutator Sentinels (`src/sentinel.rs`)
* **Role:** High-availability Neptune Cash full nodes running with `--utxo-index` enabled.
* **Mechanism:** When a Buyer submits `POST /v1/session/open` with a `utxo_commitment_hex` and root digest $H_n$, the Seller's `MutatorSentinelClient` issues a JSON-RPC 2.0 call (`utxoindex_wasMined`) to verify that the funding UTXO is confirmed in a valid L1 block before extending API credit.
* **Economic Alignment:** Operators stake `$MTR` to provide low-latency RPC verification SLAs to Seller Agents.

### 4.2 Triton Forgers (`src/forger.rs`)
* **Role:** Dedicated hardware provers generating recursive Triton VM `zk-STARK` `ProofCollection` payloads.
* **Mechanism:** Upon channel closure (`POST /v1/session/close`), `TritonForgerBatcher` validates $	ext{Tip5}^k(H_{n-k}) = H_n$ off-chain and packages a deterministic `ForgerSettlementBatch` containing the `TritonVaultWitness` (`mode_flag`, `step_count`, `terminal_preimage_elements`, and `public_root_elements`).
* **Economic Alignment:** Triton Forgers compete to prove settlement batches and broadcast shielded L1 transactions in exchange for `$MTR` proving rebates and micro-settlement fees.

---

## 5. HTTP `x402-Private/1.0` Wire Specification

### 5.1 Custom Request Headers
| Header | Encoding | Requirement | Description |
| :--- | :--- | :--- | :--- |
| `X-Neptune-Session-Id` | UUID v4 | Required on paid calls | Unique identifier returned by `/v1/session/open` |
| `X-Neptune-Preimage` | 80-char Hex | Required on paid calls | 40-byte canonical `Tip5` digest $H_{n-k}$ |
| `X-Neptune-Step-Index` | Unsigned Int | Optional | Monotonic client-side step telemetry |

### 5.2 Protocol Endpoints
1. **`POST /v1/inference` (Unauthenticated Probe):** Returns `HTTP 402 Payment Required` with a JSON `PaymentChallenge` specifying `protocol: "x402-Private/1.0"`, `hash_primitive: "Tip5 (Goldilocks 5-Element Digest)"`, `price_per_call_nau`, `min_channel_steps`, and `session_endpoint`.
2. **`POST /v1/session/open`:** Validates the 40-byte `root_digest_hex`, queries the Mutator Sentinel via `utxoindex_wasMined`, initializes RAM channel state, and returns `session_id` alongside the `SentinelReport`.
3. **`POST /v1/inference` (Authenticated Stream):** Verifies `Tip5(preimage) == last_verified_digest` in `< 0.01 ms`, decrements `remaining_steps`, rejects any duplicate/replayed preimages with `HTTP 402`, and returns the AI inference output with nanosecond verification telemetry.
4. **`POST /v1/session/close`:** Atomically removes the channel from active RAM state and outputs a locally verified `ForgerSettlementBatch` ready for `tasm/agentic_vault.tasm` proving.

---

## 6. Security Analysis & Threat Mitigation

* **Replay Attacks:** Because `last_verified_digest` advances monotonically from $H_n 
ightarrow H_{n-1} 
ightarrow \dots 
ightarrow H_{n-k}$ upon every accepted call, resubmitting any previously used preimage fails the equality check $	ext{Tip5}(H_{n-k}) = H_{n-k}$ and is immediately rejected with `HTTP 402`.
* **Budget Overrun / Griefing:** Each channel enforces a hard step ceiling $n$ matching the L1 UTXO deposit $n \cdot r$. Once `remaining_steps == 0`, further requests are rejected before inference execution.
* **Unfunded Channel Spoofing:** `MutatorSentinelClient` verifies `utxoindex_wasMined == true` prior to session activation, preventing attackers from opening channels backed by unmined or fabricated UTXO commitments.
* **Seller Abandonment:** If a Seller stops responding mid-session, the Buyer retains all unrevealed preimages ($H_{n-k-1} \dots H_0$) and reclaims the unspent UTXO balance via Path B (`mode_flag = 0`) once block height reaches $T_{	ext{expiry}}$.

---

## 7. Implementation Roadmap

* **Phase 1 (Completed):** Core HTTP `402` state machine, dual-path `tasm/agentic_vault.tasm` LockScript, and Seller/Buyer Rust reference binaries.
* **Phase 2 (Completed):** Migration to native post-quantum `Tip5` digests (`twenty-first` Goldilocks field) and automated end-to-end HTTP integration tests (`tests/e2e_channel.rs`).
* **Phase 3 (Completed):** Live Mutator Sentinel JSON-RPC client (`src/sentinel.rs` via `utxoindex_wasMined`) and Triton Forger witness batcher (`src/forger.rs` via `POST /v1/session/close`).
* **Phase 4 (Next):** Direct `triton-vm` crate execution of `tasm/agentic_vault.tasm` inside `src/forger.rs` to produce verifiable `ProofCollection` binaries and broadcast live settlement transactions to Neptune Cash testnet.

---

## References

1. **Neptune Cash Protocol:** Post-Quantum Privacy-Preserving UTXO Cryptocurrency — [https://neptune.cash](https://neptune.cash)
2. **Triton VM & Tip5 Specification:** Algebraic Hash Functions and zk-STARK Proving over the Goldilocks Field — [https://triton-vm.org](https://triton-vm.org)
3. **Repository Implementation:** `Neptune-Agentic-Commerce` (`v0.2.0`) — [https://github.com/h3rU89898888/Neptune-Agentic-Commerce](https://github.com/h3rU89898888/Neptune-Agentic-Commerce)
