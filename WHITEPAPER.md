# Neptune Agentic Commerce (`x402-Private`): Post-Quantum, Sub-Millisecond Payment Rails for Autonomous AI Agents

**Version:** 1.0  
**Settlement Layer:** Neptune Cash (`$NPT`)  
**Infrastructure Layer:** Mutator Infrastructure Program (`$MTR`)  

---

## Abstract

Autonomous AI agents require high-frequency, non-custodial micropayment rails to purchase real-time inference, proprietary datasets, and GPU compute without human intervention. Existing payment protocols expose agent transaction graphs on transparent ledgers—enabling adversarial AI surveillance, front-running, and supply-chain reverse engineering—or rely on centralized facilitators vulnerable to censorship and quantum attacks. **Neptune Agentic Commerce (`x402-Private`)** resolves this trilemma by pairing peer-to-peer algebraic hash-chain channels (`< 0.01 ms` off-chain verification) with delegated zk-STARK batch proving (**Triton Forgers**) and state synchronization (**Mutator Sentinels**) settled on **Neptune Cash (`$NPT`)**.

---

## 1. Threat Model & Design Goals

1. **Supply-Chain Confidentiality:** Prevent competitor AI models from clustering on-chain UTXO graphs to deduce which datasets, APIs, or models an autonomous swarm relies on.
2. **Sub-Millisecond Latency (`< 0.01 ms`):** Eliminate per-request blockchain confirmation delays and client-side STARK proving bottlenecks for lightweight edge agents.
3. **Strict Non-Custodial Guardrails:** Enforce hard budget caps per UTXO vault and guarantee trustless time-locked refunds if a service provider goes offline.
4. **Post-Quantum Security:** Replace elliptic-curve signatures (ECDSA/Ed25519) with algebraic Tip5 hash-chains and zk-STARK proofs inside Triton VM.

---

## 2. Cryptographic & Protocol Mechanics

### 2.1 Budget-Capped UTXO Vault (`agentic_vault.tasm`)
Before initiating an API session, the Buyer Agent locks a fixed budget $B$ in `$NPT` into a single UTXO governed by `tasm/agentic_vault.tasm`. The LockScript commits to:
- `seller_digest`: Seller Agent's receiving key hash.
- `buyer_digest`: Buyer Agent's refund key hash.
- `chain_root` ($H_n$): Terminal digest of an $n$-step algebraic hash chain $H_n = \text{Tip5}^n(\text{seed})$.
- `expiry_height`: Block height threshold for trustless auto-refund.

### 2.2 Sub-Millisecond Off-Chain Streaming (`x402-Private`)
For each API request $k \in \{1, \dots, n\}$, the Buyer Agent attaches two HTTP headers:
- `X-Neptune-Session-Id`: Unique identifier bound to the locked UTXO.
- `X-Neptune-Preimage`: Sequential preimage $H_{n-k}$.

The Seller Agent verifies $\text{Tip5}(H_{n-k}) \stackrel{?}{=} H_{n-k+1}$ in RAM in **< 0.01 ms** without touching Layer 1.

### 2.3 Delegated zk-STARK Aggregation (`$MTR` Network)
- **Mutator Sentinels:** Run `--utxo-index` RPC nodes to verify deposit inclusion (`utxoindex_wasMined`) and maintain fresh Append-Only Commitment List (AOCL) and Sliding Window Bloom Filter (SWBF) membership proofs.
- **Triton Forgers:** At session close, the Seller Agent delegates the final preimage $H_{n-k}$ and step count $k$ to a staked Triton Forger, which generates a single Triton VM `ProofCollection` proving $\text{Tip5}^k(H_{n-k}) = H_n$ across up to 10,000+ micropayments in one Layer-1 settlement transaction.

---

## 3. Economic Alignment (`$NPT` & `$MTR`)

- **Settlement Asset (`$NPT`):** Used exclusively for shielded UTXO vault collateral and Seller Agent payouts, preserving full Mutator Set unlinkability.
- **Infrastructure Coordination (`$MTR`):** Staked by Mutator Sentinels and Triton Forgers to guarantee liveness, slashing resistance against invalid proof commitments, and proportional fee routing for batch STARK generation.
