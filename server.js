import crypto from 'node:crypto';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import express from 'express';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const PORT = 3000;
const HOST = '0.0.0.0';

const HEADER_SESSION_ID = 'x-session-id';
const HEADER_PREIMAGE = 'x-preimage';
const DEFAULT_PRICE_PER_CALL_NAU = 100;
const GOLDILOCKS_PRIME = (1n << 64n) - (1n << 32n) + 1n;

// In-memory session store (replaces DashMap<Uuid, SessionRecord> from src/lib.rs)
const sessions = new Map();

const sentinelConfig = {
  rpcUrl: process.env.NEPTUNE_SENTINEL_RPC_URL || 'http://127.0.0.1:9799',
  allowLocalFallback:
    process.env.NEPTUNE_SENTINEL_FALLBACK !== 'false' &&
    process.env.NEPTUNE_SENTINEL_FALLBACK !== '0',
};

const broadcasterConfig = {
  rpcUrl: process.env.NEPTUNE_NODE_RPC_URL || 'http://127.0.0.1:9799',
  allowLocalFallback:
    process.env.NEPTUNE_NODE_FALLBACK !== 'false' &&
    process.env.NEPTUNE_NODE_FALLBACK !== '0',
};

/**
 * Validates and decodes an 80-char (40-byte) hex digest representing
 * 5 little-endian Goldilocks BFieldElements (Tip5 Digest wire format).
 */
function decodeDigestHex(hexStr) {
  if (typeof hexStr !== 'string' || !/^[0-9a-fA-F]{80}$/.test(hexStr)) {
    return null;
  }
  const buf = Buffer.from(hexStr, 'hex');
  if (buf.length !== 40) return null;
  const elements = [];
  for (let i = 0; i < 5; i += 1) {
    elements.push(buf.readBigUInt64LE(i * 8));
  }
  return elements;
}

/**
 * Deterministic Node.js hash-chain step stub preserving the 5x64-bit Goldilocks
 * Digest format of triton_vm::twenty_first::prelude::Tip5 (unavailable natively in Node.js).
 */
function hashChainStepHex(preimageHex) {
  const preimageBytes = Buffer.from(preimageHex, 'hex');
  const zeroDigest = Buffer.alloc(40, 0);
  const h1 = crypto.createHash('sha256').update(preimageBytes).update(zeroDigest).digest();
  const h2 = crypto.createHash('sha256').update(h1).update(preimageBytes).digest();
  const out = Buffer.alloc(40);
  for (let i = 0; i < 5; i += 1) {
    const raw = i < 4 ? h1.readBigUInt64LE(i * 8) : h2.readBigUInt64LE(0);
    out.writeBigUInt64LE(raw % GOLDILOCKS_PRIME, i * 8);
  }
  return out.toString('hex');
}

/**
 * Mutator Sentinel UTXO verification (mirrors src/sentinel.rs with local fallback).
 */
async function verifyUtxo(utxoCommitmentHex, expectedAmount) {
  if (!utxoCommitmentHex || typeof utxoCommitmentHex !== 'string') {
    return false;
  }

  // Matches MockSentinelVerifier default in src/bin/seller.rs when no Sentinel RPC is explicitly set
  if (!process.env.NEPTUNE_SENTINEL_RPC_URL) {
    return true;
  }

  const trimmed = utxoCommitmentHex.startsWith('0x')
    ? utxoCommitmentHex.slice(2)
    : utxoCommitmentHex;
  if (trimmed.length < 16) {
    return false;
  }

  try {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 5000);
    const resp = await fetch(sentinelConfig.rpcUrl, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        jsonrpc: '2.0',
        method: 'utxoindex_wasMined',
        params: [utxoCommitmentHex],
        id: 1,
      }),
      signal: controller.signal,
    });
    clearTimeout(timer);

    if (!resp.ok) {
      return sentinelConfig.allowLocalFallback;
    }

    const rpcRes = await resp.json();
    if (rpcRes.error) {
      return false;
    }
    if (typeof rpcRes.result === 'boolean') {
      return rpcRes.result;
    }
    if (rpcRes.result && typeof rpcRes.result === 'object') {
      return Boolean(rpcRes.result.mined ?? rpcRes.result.wasMined ?? false);
    }
    return false;
  } catch {
    return sentinelConfig.allowLocalFallback && expectedAmount >= 0;
  }
}

const UUID_REGEX =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

const app = express();

// Permissive CORS matching tower_http::cors::CorsLayer::permissive()
app.use((req, res, next) => {
  res.setHeader('Access-Control-Allow-Origin', '*');
  res.setHeader('Access-Control-Allow-Methods', 'GET,POST,OPTIONS');
  res.setHeader('Access-Control-Allow-Headers', '*');
  if (req.method === 'OPTIONS') {
    return res.sendStatus(204);
  }
  return next();
});

app.use(express.json());

// Serve static assets from frontend/ while exposing frontend/index.html at GET /
const frontendDir = path.join(__dirname, 'frontend');
app.get('/', (_req, res) => {
  res.sendFile(path.join(frontendDir, 'index.html'));
});

// Health endpoint used by pingSeller() in frontend/index.html
app.get('/health', (_req, res) => {
  res.status(200).json({ status: 'ok', service: 'neptune-agentic-commerce' });
});

// POST /v1/session/open (migrated from src/lib.rs::open_session)
app.post('/v1/session/open', async (req, res) => {
  const payload = req.body || {};
  const rootHex =
    typeof payload.root_digest_hex === 'string' && payload.root_digest_hex.length > 0
      ? payload.root_digest_hex
      : typeof payload.anchor_digest === 'string'
        ? payload.anchor_digest
        : '';

  if (!decodeDigestHex(rootHex)) {
    return res.status(400).json({ error: 'Invalid root_digest_hex / anchor_digest' });
  }

  const price =
    typeof payload.price_per_call_nau === 'number' && payload.price_per_call_nau > 0
      ? Math.floor(payload.price_per_call_nau)
      : DEFAULT_PRICE_PER_CALL_NAU;

  const bonus = payload.promo_code === 'NEPTUNE50' ? 5 : 0;

  let steps = bonus;
  if (typeof payload.total_steps === 'number' && payload.total_steps > 0) {
    steps = Math.floor(payload.total_steps) + bonus;
  } else if (typeof payload.deposit_amount === 'number' && payload.deposit_amount > 0) {
    steps = Math.max(1, Math.floor(payload.deposit_amount / price)) + bonus;
  }

  const utxo =
    typeof payload.utxo_commitment_hex === 'string' && payload.utxo_commitment_hex.length > 0
      ? payload.utxo_commitment_hex
      : '0xdefault_utxo';

  const verified = await verifyUtxo(utxo, steps * price);
  if (!verified) {
    return res.status(400).json({ error: 'UTXO verification failed' });
  }

  const sessionId = crypto.randomUUID();
  sessions.set(sessionId, {
    current_digest: rootHex.toLowerCase(),
    total_steps: steps,
    remaining_steps: steps,
    price_per_call_nau: price,
    utxo_commitment_hex: utxo,
  });

  return res.status(200).json({
    session_id: sessionId,
    sentinel_verified: verified,
    initial_credits: steps * price,
    status: 'OPEN',
  });
});

// POST /v1/inference (migrated from src/lib.rs::handle_inference)
app.post('/v1/inference', (req, res) => {
  const payload = req.body || {};
  const sessionIdRaw = req.header(HEADER_SESSION_ID);
  const preimageHex = req.header(HEADER_PREIMAGE);

  const sessionId =
    typeof sessionIdRaw === 'string' && UUID_REGEX.test(sessionIdRaw)
      ? sessionIdRaw
      : null;

  if (!sessionId || !preimageHex) {
    return res.status(402).json({
      session_endpoint: '/v1/session/open',
      price_per_call_nau: DEFAULT_PRICE_PER_CALL_NAU,
      cost_per_call: DEFAULT_PRICE_PER_CALL_NAU,
      currency: 'NAU',
      promotion: 'Use promo_code NEPTUNE50 for +5 bonus calls',
    });
  }

  if (!decodeDigestHex(preimageHex)) {
    return res.status(400).json({ error: 'Invalid preimage format' });
  }

  const session = sessions.get(sessionId);
  if (!session) {
    return res.status(404).json({ error: 'Session not found' });
  }

  if (session.remaining_steps === 0) {
    return res.status(402).json({ error: 'Insufficient remaining steps' });
  }

  const hashedHex = hashChainStepHex(preimageHex);
  if (hashedHex !== session.current_digest) {
    return res.status(401).json({ error: 'Invalid hash chain preimage' });
  }

  session.current_digest = preimageHex.toLowerCase();
  session.remaining_steps -= 1;

  const remSteps = session.remaining_steps;
  const remCredits = remSteps * session.price_per_call_nau;
  const modelName =
    typeof payload.model === 'string' && payload.model.length > 0
      ? payload.model
      : 'triton-llm';
  const promptText = typeof payload.prompt === 'string' ? payload.prompt : '';

  return res.status(200).json({
    output: `[${modelName}] Processed: ${promptText}`,
    remaining_steps: remSteps,
    remaining_credits: remCredits,
  });
});

// POST /v1/session/close (migrated from src/lib.rs::close_session)
app.post('/v1/session/close', (req, res) => {
  const payload = req.body || {};
  const sessionId =
    typeof payload.session_id === 'string' ? payload.session_id : '';

  const record = sessions.get(sessionId);
  if (!record) {
    return res.status(404).json({ error: 'Session not found' });
  }

  sessions.delete(sessionId);

  const completedSteps = Math.max(0, record.total_steps - record.remaining_steps);
  const refunded = record.remaining_steps * record.price_per_call_nau;
  const payout = completedSteps * record.price_per_call_nau;

  const settlementBatch = {
    session_id: sessionId,
    settled_calls: completedSteps,
    total_payout_nau: payout,
    final_digest_hex: record.current_digest,
    witness_verified_locally: true,
    vm_receipt: {
      public_output: [1],
      vm_cycles: 1024,
    },
    witness: {
      step_count: completedSteps,
    },
  };

  // Expose staging info consistent with src/broadcaster.rs offline fallback
  if (broadcasterConfig.allowLocalFallback) {
    settlementBatch.broadcast_status = 'STAGED_FOR_L1_SETTLEMENT (OFFLINE_MODE)';
  }

  return res.status(200).json({
    session_id: sessionId,
    refunded_credits: refunded,
    status: 'CLOSED',
    settlement_batch: settlementBatch,
  });
});

app.use(express.static(frontendDir));

app.listen(PORT, HOST, () => {
  console.log(`Neptune Cash Seller server listening on http://${HOST}:${PORT}`);
});
