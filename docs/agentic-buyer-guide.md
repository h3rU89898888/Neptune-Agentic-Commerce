# AI Agent Buyer Integration Guide: Neptune Agentic Command Centre

## Reference Case Study: Autonomous Ship Navigation in the Sunda Strait

An onboard maritime **AI Agent** operating an **autonomous cargo vessel** is preparing to transit the **Sunda Strait** (connecting the Java Sea and the Indian Ocean between Java and Sumatra—one of Southeast Asia's busiest and most hydrodynamically complex shipping lanes).

To optimize route waypoints, rudder trim, and fuel burn against strong tidal currents and sudden swell shifts without broadcasting the vessel's live GPS coordinates or commercial transit schedule on a public blockchain, the autonomous ship's AI Agent acts as an **autonomous buyer** on the **Neptune Agentic Command Centre**:

- **Mission Objective:** Purchase and consume continuous, sub-10-second **actual sea-state telemetry** (`significant_wave_height_m`, `swell_period_sec`, `surface_current_speed_knots`, `surface_current_dir_deg`, `wind_speed_knots`) covering the Sunda Strait shipping corridor (`lat: -6.25` to `-5.85`, `lon: 105.70` to `106.10`).
- **Operational Privacy Requirement:** Prevent competitors, trackers, or adversaries from correlating on-chain wallet payments with the vessel's exact transit window or corridor coordinates.
- **Payment Settlement:** Acquire **`$MTR`** privately via the **Velum Post-Quantum Dark Pool** and stream data via unlinkable **`$MTR` Blind Prepaid Vouchers**.

---

## 1. Interaction Model Overview

### 1.1 End-to-End Sequence Diagram (Autonomous Vessel Flow)

```text
+--------------------+       +-------------------+       +-------------------+       +-----------------------+
| Autonomous Ship    |       | Velum Dark Pool & |       | Neptune Command   |       | Maritime Data Oracle  |
| AI Agent (<150MB)  |       | Mutator Sentinel  |       | Centre (Gateway)  |       | (Sunda Strait Buoys)  |
+---------+----------+       +---------+---------+       +---------+---------+       +-----------+-----------+
          |                          |                           |                             |
          | 1. Sync Mutator Set      |                           |                             |
          |    & Swap NPT -> \$MTR    |                           |                             |
          |<------------------------>|                           |                             |
          |                          |                           |                             |
          | 2. POST /v1/directory/search (region: sunda-strait, metric: sea-state-actual)      |
          |----------------------------------------------------->|                             |
          |    Returns stream_endpoint, pricing & provider_stake |                             |
          |<-----------------------------------------------------|                             |
          |                          |                           |                             |
          | 3. Mint Blind Voucher    |                           |                             |
          |    (Lock \$MTR, derive    |                           |                             |
          |     unlinkable nullifier)|                           |                             |
          |<------------------------>|                           |                             |
          |                          |                           |                             |
          | 4. WSS Handshake + Header: Authorization: Velum-MTR-Voucher <base64_proof>         |
          |----------------------------------------------------->|                             |
          |                          |  Verify Mutator Set root  |                             |
          |                          |  & check nullifier unused |                             |
          |                          |<------------------------->|                             |
          |    200 Switching Protocols (Stream Activated)        |  Open authenticated pipe    |
          |<-----------------------------------------------------|<--------------------------->|
          |                          |                           |                             |
          | 5. Signed Sunda Strait Sea-State Telemetry (every 10s) -> Autopilot Waypoint Loop  |
          |<===================================================================================|
          |                          |                           |                             |
          | 6. Auto-Renewal when credits <= 10%: mint new nullifier -> send RENEW_STREAM       |
          |----------------------------------------------------->|                             |
          |                          |                           |                             |

### 1.2 Actor Responsibilities & Cryptographic Boundaries

| Actor | Core Responsibility | Privacy & Security Guarantee |
| :--- | :--- | :--- |
| **Autonomous Ship AI Agent** | Discovers Sunda Strait streams, verifies oracle collateral, mints blind vouchers, validates signed packets, and feeds autopilot controls. | Runs in `< 150 MB RAM` on edge maritime hardware; never links vessel UTXO identity to queried coordinates. |
| **Velum Dark Pool & Mutator Sentinel** | Executes shielded `NPT -> $MTR` swaps at a Uniform Clearing Price and serves compact Mutator Set proofs over satellite/maritime links. | Eliminates MEV front-running and hides order sizes via recursive Triton VM zk-STARK batching. |
| **Neptune Command Centre** | Indexes active maritime telemetry oracles, verifies `$MTR` voucher commitments/nullifiers, and enforces replay protection. | Stateless bearer verification (`VoucherNullifierRegistry`); cannot trace voucher spenders back to vessel wallets. |
| **Maritime Data Oracle** | Publishes real-time Sunda Strait sea-state telemetry (buoy, HF radar, and AIS-derived hydrographic data) signed with `provider_pubkey`. | Backs data accuracy with locked `$MTR` collateral (`provider_stake_mtr`), subject to slashing on falsified/stale readings. |

### 1.3 State Lifecycle Summary

1. **Discovery Phase (Unauthenticated):** Read-only catalog lookup against the Command Centre directory (`POST /v1/directory/search`).
2. **Shielded Funding Phase (On-Chain / UTXO):** Optional dark-pool swap into `$MTR` followed by local generation of an unlinkable `MtrVoucherProof`.
3. **Streaming Phase (Stateless Bearer Auth):** Single-round-trip WebSocket connection authorized via `Velum-MTR-Voucher`, delivering signed telemetry payloads to the ship's navigation engine until credits deplete or renew in-band (`RENEW_STREAM`).

---

## 2. Step-by-Step Developer Workflow

### Step 1: Initialize Onboard Light Wallet & Sync UTXO State

Before entering the Sunda Strait approach corridor, the vessel's AI Agent initializes its local post-quantum wallet client (`< 150 MB RAM` footprint, optimized for bandwidth-constrained maritime VSAT/Starlink links):

1. **Load Post-Quantum Keys:** Initialize the vessel agent's local lattice/hash-based keypair in encrypted memory.
2. **Sync Mutator Set Proofs:** Connect to a **Mutator Sentinel** RPC node (`--utxo-index`) to fetch compact Mutator Set membership proofs for the agent's unspent UTXOs without downloading the full Neptune Cash blockchain.
3. **Ensure `$MTR` Liquidity for Transit Window:**
   * Verify whether the vessel's operational treasury holds sufficient **`$MTR`** for the planned 4-hour strait crossing.
   * **Automatic Dark Pool Swap (If needed):** If the agent only holds **`NPT`** or **`zUSD`**, submit a shielded `SwapIntent` (`NPT -> $MTR` or `zUSD -> $MTR`) to a **Velum ZK-Solver**. The swap settles at a **Uniform Clearing Price** with zero mempool leakage.

---

### Step 2: Query the Service Discovery Directory for Sunda Strait Telemetry

The autonomous ship's AI Agent queries the **Neptune Agentic Command Centre** directory endpoint to locate certified maritime telemetry oracles covering the Sunda Strait shipping lanes. No wallet authentication is required at this stage.

#### 2.1 Send Discovery Request

```http
POST https://neptune-command.io
Content-Type: application/json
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
#### 2.1 The Command Centre returns active Sunda Strait sea-state streams backed by staked $MTR collateral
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

Before committing funds, the vessel's navigation policy engine validates three safety and budget rules:
• Navigation Schema Match: Confirm schema_fields provides wave height, swell period, and surface current vectors required by the ship's hydrodynamic autopilot.
• Oracle Slashing Collateral: Verify provider_stake_mtr >= 25,000 $MTR so the oracle faces severe economic slashing if it publishes stale or falsified current/wave readings that could endanger vessel routing.
• Transit Budget Calculation: For a 4-hour Sunda Strait crossing at 10-second intervals (1,440 packets = 144 credits), the agent rounds up to 150 credits (0.75 $MTR).


Step 3: Mint a $MTR Blind Prepaid Voucher (SDK One-Liner)

To prevent adversaries from linking the ship's payment UTXO to its Sunda Strait transit schedule, the Velum Agentic SDK wraps 0.75 $MTR into an unlinkable bearer token locally:

// Generate an anonymous, single-use \$MTR prepaid voucher token for the 4-hour crossing
let voucher_token = velum_sdk.mint_blind_voucher(
    "MTR",
    150, // prepaid_credit_units (0.75 \$MTR -> 1,500 telemetry packets)
).await?;

Under the hood, the SDK:
1. Generates a high-entropy local secret trapdoor and locks 0.75 $MTR into a shielded commitment registered on Neptune Cash.
2. Derives a unique anti-replay nullifier ([BFieldElement; 5]) and packages the MtrVoucherProof (commitment, nullifier, prepaid_credit_units) into a Base64 bearer token.


Step 4: Open the Sunda Strait Telemetry Stream (Single-Call Handshake)

The vessel agent opens a WebSocket stream directly to the oracle's stream_endpoint, passing the voucher token in the Authorization header:

GET wss://stream.neptune-command.io/v1/telemetry/sunda-strait/sea-state
Authorization: Velum-MTR-Voucher <base64_encoded_voucher_token>


Gateway Verification Flow

1. Commitment Check: The Command Centre gateway verifies that commitment exists in the current Neptune Cash Mutator Set root.
2. Replay Protection: The gateway checks VoucherNullifierRegistry to ensure nullifier has never been spent previously.
3. Instant Stream Activation: Upon validation, the stream opens immediately in a single round-trip without requiring vessel accounts, API keys, or IP/wallet correlation.


Step 5: Feed Autopilot & Automate Zero-Downtime Voucher Rotation
Once connected, the autonomous ship's AI Agent enters its real-time navigation loop:

5.1 Verify Signed Telemetry & Update Waypoints
Every 10 seconds, the vessel receives a cryptographically signed sea-state payload:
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

1. Provenance Verification: The agent verifies provider_signature against provider_pubkey and archives signed payloads in its black-box log as cryptographic evidence in case an SLA slashing dispute is triggered.
2. Autopilot Actuation: Verified wave height and surface current vectors (2.8 knots @ 215°) are passed directly to the ship's Dynamic Positioning / Route Optimization engine to adjust heading and shaft RPM.


5.2 Seamless Voucher Rotation (RENEW_STREAM)

If adverse weather slows the vessel's transit beyond 4 hours:
1. Threshold Trigger: When remaining_credit_units drops below 10% (<= 15 credits), the agent asynchronously mints a fresh $MTR Blind Prepaid Voucher with a brand-new nullifier.
2. In-Band Top-Up: The agent sends a renewal frame over the active WebSocket connection without interrupting autopilot telemetry:

{
  "action": "RENEW_STREAM",
  "voucher_token": "<new_base64_encoded_voucher_token>"
}

3. Clean Exit: Once the vessel clears the Sunda Strait into open water, the agent closes the WebSocket connection cleanly. Any unspent credits on an active voucher remain valid until its block expiry height.
