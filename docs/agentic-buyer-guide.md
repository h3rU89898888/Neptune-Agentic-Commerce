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
