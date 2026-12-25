/**
 * Minimal Apple MusicKit Developer Token issuer for NkShawa.
 * Intended to run on 127.0.0.1 behind an HTTPS reverse proxy.
 *
 * Required environment variables at startup:
 *   APPLE_TEAM_ID          - 10-character Apple Developer Team ID
 *   APPLE_KEY_ID           - 10-character MusicKit Key ID
 *   APPLE_PRIVATE_KEY_PATH - Path to the .p8 (PKCS#8 EC P-256) private key file
 *
 * Optional:
 *   PORT                   - Local TCP port on 127.0.0.1 (default: 8787)
 */
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";

const HOST = "127.0.0.1";
const PORT = Number.parseInt(process.env.PORT ?? "8787", 10);
const TOKEN_TTL_SECONDS = 3600;

const TEAM_ID = (process.env.APPLE_TEAM_ID ?? "").trim();
const KEY_ID = (process.env.APPLE_KEY_ID ?? "").trim();
const KEY_PATH = (process.env.APPLE_PRIVATE_KEY_PATH ?? "").trim();

if (!/^[A-Z0-9]{10}$/.test(TEAM_ID) || !/^[A-Z0-9]{10}$/.test(KEY_ID) || !KEY_PATH) {
  console.error("Missing required env vars: APPLE_TEAM_ID, APPLE_KEY_ID, APPLE_PRIVATE_KEY_PATH");
  process.exit(1);
}
if (!Number.isInteger(PORT) || PORT < 1 || PORT > 65535) {
  console.error("Invalid PORT value");
  process.exit(1);
}

const privateKey = crypto.createPrivateKey({
  key: fs.readFileSync(KEY_PATH, "utf8"),
  format: "pem",
});

if (privateKey.asymmetricKeyType !== "ec" || privateKey.asymmetricKeyDetails?.namedCurve !== "prime256v1") {
  console.error("APPLE_PRIVATE_KEY_PATH must be an EC (P-256) private key");
  process.exit(1);
}

function b64url(input) {
  return Buffer.from(input).toString("base64url");
}

function issueToken() {
  const now = Math.floor(Date.now() / 1000);
  const header = b64url(JSON.stringify({ alg: "ES256", kid: KEY_ID }));
  const payload = b64url(JSON.stringify({ iss: TEAM_ID, iat: now, exp: now + TOKEN_TTL_SECONDS }));
  const signingInput = `${header}.${payload}`;
  const signature = crypto.sign("sha256", Buffer.from(signingInput, "ascii"), {
    key: privateKey,
    dsaEncoding: "ieee-p1363",
  });
  return `${signingInput}.${signature.toString("base64url")}`;
}

function sendJson(res, status, body, extraHeaders = {}) {
  const data = Buffer.from(JSON.stringify(body), "utf8");
  res.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Content-Length": data.length,
    "Cache-Control": "no-store",
    Pragma: "no-cache",
    "X-Content-Type-Options": "nosniff",
    ...extraHeaders,
  });
  res.end(data);
}

const server = http.createServer((req, res) => {
  let pathname = "/";
  try {
    pathname = new URL(req.url ?? "/", `http://${HOST}`).pathname;
  } catch {
    return sendJson(res, 400, { error: "bad_request" });
  }

  if (pathname !== "/apple-token") {
    return sendJson(res, 404, { error: "not_found" });
  }

  if (req.method !== "GET") {
    return sendJson(res, 405, { error: "method_not_allowed" }, { Allow: "GET" });
  }

  try {
    return sendJson(res, 200, { token: issueToken() });
  } catch {
    return sendJson(res, 500, { error: "token_sign_failed" });
  }
});

server.requestTimeout = 5000;
server.headersTimeout = 3000;
server.keepAliveTimeout = 5000;

server.listen(PORT, HOST, () => {
  console.log(`MusicKit issuer listening on http://${HOST}:${PORT}/apple-token`);
});

for (const sig of ["SIGINT", "SIGTERM"]) {
  process.on(sig, () => {
    server.close(() => process.exit(0));
  });
}
