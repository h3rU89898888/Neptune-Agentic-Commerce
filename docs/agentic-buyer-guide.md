# AI Agent Buyer Integration Guide

## Neptune Agentic Command Centre

> **Reference case study:** Autonomous ship navigation in the Sunda Strait  
> **Integration pattern:** Private `$MTR` funding → service discovery → blind prepaid voucher → signed telemetry stream → automatic renewal.
>
> **Status:** Conceptual integration specification. Endpoints, SDK calls, cryptographic guarantees, and sample telemetry are illustrative and require implementation and validation before operational use.

## 1. Mission Scenario

An onboard **AI Agent** operating an **autonomous cargo vessel** prepares to transit the **Sunda Strait**, between Java and Sumatra. The agent needs timely sea-state observations for route optimization while minimizing disclosure of the vessel's wallet identity and commercial transit schedule.

| Parameter | Requirement |
|---|---|
| **Mission** | Purchase and consume sea-state telemetry at 10-second intervals |
| **Area of interest** | Latitude `-6.25` to `-5.85`; longitude `105.70` to `106.10` |
| **Required fields** | `significant_wave_height_m`, `swell_period_sec`, `surface_current_speed_knots`, `surface_current_dir_deg`, `wind_speed_knots` |
| **Privacy objective** | Avoid publicly linking payment UTXOs to a vessel's transit window or queried coordinates |
| **Funding** | Private `NPT → $MTR` or `zUSD → $MTR` swap via Velum |
| **Payment instrument** | `$MTR` blind prepaid voucher |
| **Operational target** | Edge agent footprint `< 150 MB RAM` |

> **Navigation safety:** External telemetry is advisory input. It must be freshness-checked, quality-controlled, and fused with onboard sensors and certified navigation systems. Cryptographic signatures prove origin and integrity, not measurement accuracy.

---

## 2. Architecture and Interaction Model

### 2.1 End-to-end sequence

```mermaid
sequenceDiagram
    autonumber
    participant A as Autonomous Ship AI Agent
    participant V as Velum Dark Pool / Mutator Sentinel
    participant N as Neptune Command Centre
    participant O as Maritime Data Oracle
    A->>V: Sync Mutator Set proofs; swap NPT/zUSD to MTR if needed
    V-->>A: Updated proofs and available MTR
    A->>N: POST /v1/directory/search
    N-->>A: Stream endpoint, pricing, stake and schema
    A->>V: Lock MTR; create blind voucher proof
    V-->>A: Commitment / proof material
    A->>N: WebSocket upgrade + voucher authorization
    N->>V: Validate commitment and proof root
    V-->>N: Proof verification result
    N->>N: Check nullifier and credit entitlement
    N-->>A: 101 Switching Protocols
    O-->>A: Signed telemetry every 10 seconds
    opt Remaining credits <= 10%
        A->>V: Mint fresh voucher and nullifier
        A->>N: RENEW_STREAM with new voucher
        N-->>A: Renewal accepted
    end
    A->>N: Close WebSocket after transit
```

> GitHub renders the Mermaid diagram in Markdown preview. For portability, the sequence is also summarized in the numbered steps below.

### 2.2 Actor responsibilities

| Actor | Core responsibility | Intended security boundary |
|---|---|---|
| **Autonomous Ship AI Agent** | Discover streams, validate collateral and signed telemetry, manage vouchers, supply navigation advisory data | Keep payment credentials local; minimize wallet-to-location linkage |
| **Velum Dark Pool & Mutator Sentinel** | Shielded asset exchange, compact UTXO/Mutator Set proof distribution | Proposed private matching and proof mechanisms; privacy properties require audit |
| **Neptune Command Centre** | Directory, voucher validation, credit accounting and replay protection | Reject reused nullifiers; avoid unnecessary identity collection |
| **Maritime Data Oracle** | Publish timestamped, signed buoy/HF radar/other validated measurements | Data provenance, collateral and dispute/slashing policy |

### 2.3 State lifecycle

1. **Discovery (unauthenticated):** Query `POST /v1/directory/search`.
2. **Shielded funding:** Obtain `$MTR`, lock value, and generate an `MtrVoucherProof`.
3. **Streaming:** Authenticate the WebSocket upgrade with `Velum-MTR-Voucher`.
4. **Renewal:** Rotate to a fresh voucher and nullifier before credits expire.
5. **Closure:** Stop streaming, retain audit evidence, and handle remaining credit according to voucher policy.

---

## 3. Developer Workflow

### Step 1. Initialize onboard wallet and synchronize UTXO state

1. Load post-quantum key material into encrypted local memory.
2. Connect to a **Mutator Sentinel** RPC service with UTXO indexing enabled (`--utxo-index`) to obtain compact membership proofs.
3. Estimate the four-hour telemetry budget and verify the `$MTR` balance.
4. If required, submit a shielded `SwapIntent` for `NPT → $MTR` or `zUSD → $MTR` to a Velum ZK-Solver.
5. Confirm settlement and proof finality before attempting voucher minting.

**Design target:** `< 150 MB RAM` and bandwidth-aware synchronization over maritime VSAT/Starlink links. This is a target, not a benchmark result.

### Step 2. Discover Sunda Strait telemetry services

**Illustrative endpoint:** `POST /v1/directory/search` on the Neptune Command Centre API.

#### 2.1 Request

```http
POST /v1/directory/search HTTP/1.1
Host: neptune-command.io
Content-Type: application/json
```

```json
{
  "category": "maritime-telemetry",
  "metric": "sea-state-actual",
  "region": {
    "name": "sunda-strait",
    "bbox": [-6.25, 105.70, -5.85, 106.10]
  },
  "requirements": {
    "max_latency_ms": 5000,
    "min_update_interval_sec": 10,
    "payment_asset": "MTR"
  }
}
```

> **API clarification:** The original example used `min_update_interval_sec: 10` for a desired update every 10 seconds. The API contract must explicitly define whether this means a minimum or maximum interval; a `max_update_interval_sec` field may be more appropriate.

#### 2.2 Example directory response

```json
{
  "services": [
    {
      "service_id": "sunda-strait-sea-state-actual-v1",
      "provider_pubkey": "0x9a8f4c12e8b077d1904f2a66c31e8890b5d131c4",
      "provider_stake_mtr": 50000,
      "sla_uptime_pct": 99.8,
      "stream_endpoint": "wss://stream.neptune-command.io/v1/telemetry/sunda-strait/sea-state",
      "pricing": {
        "asset": "MTR",
        "rate_per_credit_mtr": "0.005",
        "packets_per_credit": 10,
        "min_voucher_credits": 50
      },
      "schema_fields": [
        "significant_wave_height_m",
        "swell_period_sec",
        "surface_current_speed_knots",
        "surface_current_dir_deg",
        "wind_speed_knots",
        "barometric_pressure_hpa"
      ]
    }
  ]
}
```

> All hostnames, public keys, stakes and SLA figures above are **illustrative sample values**, not verified live services.

#### 2.3 Pre-purchase policy checks

- **Schema:** Require wave height, swell period, surface-current speed and direction.
- **Collateral:** Require `provider_stake_mtr >= 25000` under the proposed policy. Verify on-chain collateral and the enforceability of slashing, not merely the directory claim.
- **Freshness:** Reject stale or out-of-order telemetry and enforce a defined timestamp tolerance.
- **Budget:** At one packet per 10 seconds, a four-hour crossing requires **1,440 packets**. With 10 packets per credit, this is **144 credits**. Round up to **150 credits**, costing **0.75 `$MTR`**, with capacity for **1,500 packets** (4 hours 10 minutes).

| Budget item | Calculation | Result |
|---|---|---:|
| Transit duration | `4 × 60 × 60` | 14,400 s |
| Packet count | `14,400 / 10` | 1,440 |
| Required credits | `1,440 / 10` | 144 |
| Purchased credits | Rounded up | 150 |
| Voucher value | `150 × 0.005 MTR` | **0.75 MTR** |
| Covered duration | `1,500 × 10 s` | **4 h 10 min** |

### Step 3. Mint a blind prepaid `$MTR` voucher

**Illustrative Rust-like SDK pseudocode:**

```rust
// Lock 0.75 MTR to fund 150 credits (1,500 telemetry packets).
let voucher_token = velum_sdk
    .mint_blind_voucher("MTR", 150)
    .await?;
```

Proposed SDK internals:

1. Generate a high-entropy local secret and shielded commitment.
2. Lock **0.75 `$MTR`** into the voucher commitment on Neptune Cash.
3. Derive a unique anti-replay nullifier, represented in the proposed design as `[BFieldElement; 5]`.
4. Package commitment, nullifier and `prepaid_credit_units` into an `MtrVoucherProof`.
5. Encode the proof as a Base64 bearer token for the gateway.

**Security requirement:** A nullifier must be revealed only as specified by the proof protocol. A simple Base64 token is encoding, not encryption or anonymity by itself.

### Step 4. Open the WebSocket telemetry stream

The agent initiates a TLS-protected WebSocket upgrade to the returned `stream_endpoint`.

```http
GET /v1/telemetry/sunda-strait/sea-state HTTP/1.1
Host: stream.neptune-command.io
Upgrade: websocket
Connection: Upgrade
Authorization: Velum-MTR-Voucher BASE64_ENCODED_VOUCHER_TOKEN
```

**Gateway verification:**

1. Validate the voucher proof against the accepted Neptune Cash commitment/root state.
2. Check the `VoucherNullifierRegistry` and atomically reject previously spent nullifiers.
3. Confirm voucher expiry, available credits and permitted service scope.
4. Accept the WebSocket upgrade (`101 Switching Protocols`) and begin delivery.

> **Implementation caveat:** A production gateway needs a defined atomic redemption/credit-accounting protocol, double-spend handling, chain reorganization policy, TLS authentication and a threat model for IP/network metadata. Voucher unlinkability alone does not hide the ship's IP address or network route.

### Step 5. Verify telemetry and supply the navigation engine

#### 5.1 Signed packet example

```json
{
  "stream_id": "sunda-strait-sea-state-actual-v1",
  "timestamp_utc": "2026-12-30T03:35:00Z",
  "coordinates": { "lat": -6.0421, "lon": 105.9104 },
  "telemetry": {
    "significant_wave_height_m": 1.45,
    "swell_period_sec": 8.2,
    "surface_current_speed_knots": 2.8,
    "surface_current_dir_deg": 215,
    "wind_speed_knots": 14.5,
    "barometric_pressure_hpa": 1010.8
  },
  "provider_signature": "0x7f3a...9e12",
  "remaining_credit_units": 149
}
```

> The readings and signature above are **synthetic examples**; the abbreviated signature is not cryptographically verifiable.

**Agent validation loop:**

1. Verify `provider_signature` against the authenticated `provider_pubkey` using a specified canonical serialization and signature algorithm.
2. Check timestamp freshness, coordinate bounds, units, plausible ranges, sensor quality and sequence continuity.
3. Archive validated packets and verification metadata in the vessel's black-box/audit log.
4. Fuse verified observations with onboard radar, GNSS, inertial/navigation sensors and established marine safety logic.
5. Supply bounded advisory inputs to the route optimization system; preserve operator override and fail-safe modes.

**Example observation:** Surface current **2.8 knots at 215°**. The direction convention (toward vs. from, true vs. magnetic) must be explicitly specified before any navigation computation.

#### 5.2 Seamless voucher rotation: `RENEW_STREAM`

When `remaining_credit_units <= 15` (10% of a 150-credit voucher), mint a fresh voucher with a new nullifier and renew over the existing connection.

```json
{
  "action": "RENEW_STREAM",
  "voucher_token": "NEW_BASE64_ENCODED_VOUCHER_TOKEN"
}
```

**Renewal procedure:**

1. Trigger asynchronous voucher minting before the threshold is reached, allowing for satellite latency and chain settlement.
2. Submit `RENEW_STREAM` in-band and await an explicit acknowledgment.
3. Continue using the existing entitlement until renewal is accepted or a defined grace period expires.
4. On failure, retry with idempotency safeguards and activate the navigation system's telemetry-loss fallback.
5. Close the WebSocket after leaving the corridor; reconcile unspent credits according to the voucher's expiry and refund rules.

---


*Document: AI Agent Buyer Integration Guide | Neptune Agentic Command Centre | Sunda Strait reference case study.*
