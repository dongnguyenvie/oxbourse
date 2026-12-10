/** Helpers of the demo video scripts: API calls, TOTP and psql, all against a local stack. */
import { spawnSync } from 'node:child_process';
import { createHmac, randomUUID } from 'node:crypto';

export const API_URL = 'http://127.0.0.1:7001';
export const WEB_URL = 'http://localhost:3001';
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function api(method, path, { token, body } = {}) {
  const res = await fetch(API_URL + path, {
    method,
    headers: {
      'content-type': 'application/json',
      'idempotency-key': randomUUID(),
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await res.json().catch(() => ({}));
  if (!res.ok)
    throw new Error(`${method} ${path}: ${res.status} ${json.code ?? ''} ${json.detail ?? ''}`.trim());
  return json;
}

/** The current TOTP code of a base32 secret (RFC 6238: SHA-1, 6 digits, 30 s). */
export function totp(secret, now = Date.now()) {
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  let bits = '';
  for (const c of secret.toUpperCase().replace(/=+$/, ''))
    bits += alphabet.indexOf(c).toString(2).padStart(5, '0');
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(now / 30_000)));
  const mac = createHmac('sha1', key).update(counter).digest();
  const offset = mac[mac.length - 1] & 0xf;
  return String((mac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

/** Runs SQL with `psql` on `url`; returns the unaligned output. */
export function psql(url, sql) {
  const res = spawnSync('psql', [url, '-X', '-q', '-At', '-v', 'ON_ERROR_STOP=1', '-c', sql], {
    encoding: 'utf8',
  });
  if (res.error) throw new Error(`psql not found (${res.error.message}): install the Postgres client tools`);
  if (res.status !== 0) throw new Error(`psql: ${res.stderr.trim()}`);
  return res.stdout.trim();
}

/** A member created by email + password, already onboarded. */
export async function apiMember(db, email, password, name) {
  const { versions } = await api('GET', '/v1/legal-documents');
  const version = (type) => versions.find((v) => v.type === type).version;
  const { session } = await api('POST', '/v1/auth/password/sign-up', {
    body: {
      email,
      password,
      consent: { termsVersion: version('TERMS'), privacyVersion: version('PRIVACY') },
      device: { deviceId: randomUUID(), platform: 'WEB' },
    },
  });
  activate(db, email, name);
  return { token: session.accessToken, id: session.user.id };
}

/** What onboarding sets: ACTIVE, a name and a time zone. */
export function activate(db, email, name) {
  psql(
    db,
    `UPDATE users SET status = 'ACTIVE', name = '${name}', first_name = '${name}', time_zone = 'UTC',
       onboarding_completed_at = now() WHERE email = '${email}'`,
  );
}
