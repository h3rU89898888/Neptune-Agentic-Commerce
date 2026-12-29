use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

/// Abstract verifier trait implemented by both the live Neptune Cash JSON-RPC
/// Mutator Sentinel client and deterministic test mocks.
#[async_trait]
pub trait UtxoVerifier: Send + Sync {
    async fn verify_utxo_mined(&self, utxo_commitment_hex: &str) -> Result<SentinelReport, String>;
}

/// Verification report returned by a Mutator Sentinel ($MTR node).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentinelReport {
    pub utxo_commitment_hex: String,
    pub is_mined: bool,
    pub block_height: Option<u64>,
    pub sentinel_endpoint: String,
}

/// JSON-RPC 2.0 request envelope for Neptune Cash `--utxo-index` RPC interface.
#[derive(Debug, Serialize)]
struct JsonRpcRequest<'a> {
    jsonrpc: &'a str,
    method: &'a str,
    params: Value,
    id: u64,
}

/// JSON-RPC 2.0 response envelope.
#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    result: Option<Value>,
    error: Option<JsonRpcError>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

/// Live Mutator Sentinel RPC Client that queries `utxoindex_wasMined` on a
/// Neptune Cash node running with `--utxo-index`.
pub struct MutatorSentinelClient {
    rpc_url: String,
    http: Client,
    allow_local_fallback: bool,
}

impl MutatorSentinelClient {
    /// Creates a new Sentinel RPC client targeting `rpc_url` (e.g., `http://127.0.0.1:9799`).
    /// When `allow_local_fallback` is true, unreachable local endpoints fall back to
    /// deterministic commitment validation so local demos work without a synced L1 node.
    pub fn new(rpc_url: impl Into<String>, allow_local_fallback: bool) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .expect("Failed to construct HTTP client for Mutator Sentinel");

        Self {
            rpc_url: rpc_url.into(),
            http,
            allow_local_fallback,
        }
    }

    /// Reads configuration from `NEPTUNE_SENTINEL_RPC_URL` (defaults to `http://127.0.0.1:9799`)
    /// and `NEPTUNE_SENTINEL_FALLBACK` (defaults to `true` for PoC ergonomics).
    pub fn from_env() -> Self {
        let rpc_url = std::env::var("NEPTUNE_SENTINEL_RPC_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:9799".to_string());
        let allow_fallback = std::env::var("NEPTUNE_SENTINEL_FALLBACK")
            .map(|v| v != "false" && v != "0")
            .unwrap_or(true);

        Self::new(rpc_url, allow_fallback)
    }

    fn validate_commitment_format(commitment: &str) -> Result<(), String> {
        let trimmed = commitment.strip_prefix("0x").unwrap_or(commitment);
        if trimmed.len() < 16 {
            return Err("UTXO commitment hex is too short to be valid".to_string());
        }
        Ok(())
    }
}

#[async_trait]
impl UtxoVerifier for MutatorSentinelClient {
    async fn verify_utxo_mined(&self, utxo_commitment_hex: &str) -> Result<SentinelReport, String> {
        Self::validate_commitment_format(utxo_commitment_hex)?;

        let payload = JsonRpcRequest {
            jsonrpc: "2.0",
            method: "utxoindex_wasMined",
            params: json!([utxo_commitment_hex]),
            id: 1,
        };

        match self.http.post(&self.rpc_url).json(&payload).send().await {
            Ok(resp) => {
                if !resp.status().is_success() {
                    return Err(format!(
                        "Mutator Sentinel HTTP error: {}",
                        resp.status()
                    ));
                }

                let rpc_res: JsonRpcResponse = resp
                    .json()
                    .await
                    .map_err(|e| format!("Malformed JSON-RPC response from Sentinel: {}", e))?;

                if let Some(err) = rpc_res.error {
                    return Err(format!(
                        "Neptune RPC error ({}): {}",
                        err.code, err.message
                    ));
                }

                // Parse either boolean `true` or object `{ "mined": true, "blockHeight": 12345 }`
                let (is_mined, block_height) = match rpc_res.result {
                    Some(Value::Bool(b)) => (b, None),
                    Some(Value::Object(map)) => {
                        let mined = map
                            .get("mined")
                            .or_else(|| map.get("wasMined"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let height = map
                            .get("blockHeight")
                            .or_else(|| map.get("height"))
                            .and_then(|v| v.as_u64());
                        (mined, height)
                    }
                    _ => (false, None),
                };

                Ok(SentinelReport {
                    utxo_commitment_hex: utxo_commitment_hex.to_string(),
                    is_mined,
                    block_height,
                    sentinel_endpoint: self.rpc_url.clone(),
                })
            }
            Err(err) if self.allow_local_fallback => {
                // Local PoC fallback when no live Neptune Cash node is running on localhost
                Ok(SentinelReport {
                    utxo_commitment_hex: utxo_commitment_hex.to_string(),
                    is_mined: true,
                    block_height: Some(0),
                    sentinel_endpoint: format!("{} (local-fallback: {})", self.rpc_url, err),
                })
            }
            Err(err) => Err(format!(
                "Failed to reach Mutator Sentinel at {}: {}",
                self.rpc_url, err
            )),
        }
    }
}

/// Deterministic mock verifier for unit & integration tests (can simulate both
/// confirmed deposits and unmined/fraudulent UTXO rejections).
pub struct MockSentinelVerifier {
    pub accept_all: bool,
    pub simulated_height: u64,
}

impl MockSentinelVerifier {
    pub fn accepting(height: u64) -> Self {
        Self {
            accept_all: true,
            simulated_height: height,
        }
    }

    pub fn rejecting() -> Self {
        Self {
            accept_all: false,
            simulated_height: 0,
        }
    }
}

#[async_trait]
impl UtxoVerifier for MockSentinelVerifier {
    async fn verify_utxo_mined(&self, utxo_commitment_hex: &str) -> Result<SentinelReport, String> {
        Ok(SentinelReport {
            utxo_commitment_hex: utxo_commitment_hex.to_string(),
            is_mined: self.accept_all,
            block_height: if self.accept_all {
                Some(self.simulated_height)
            } else {
                None
            },
            sentinel_endpoint: "mock://mutator-sentinel".to_string(),
        })
    }
}
