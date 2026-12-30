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
