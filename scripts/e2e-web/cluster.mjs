#!/usr/bin/env node
/**
 * Cluster smoke (ENG-488): a chat message sent through one `oxb_bin_api --worker=false` instance
 * reaches a realtime socket on the other instance over Redis pubsub. Run by hand against a running
 * cluster (README.md here): `E2E_API_URL` and `E2E_API_URL_2` name the two API instances,
 * `E2E_MAILPIT_URL` the Mailpit that receives the OTP mail, `DATABASE_URL` the shared (local) database.
 *
 * Usage: node scripts/e2e-web/cluster.mjs   (exits 1 on any failure)
 */
import { spawnSync } from 'node:child_process';

const env = process.env;
const API_1 = (env.E2E_API_URL ?? 'http://127.0.0.1:7001').replace(/\/$/, '');
const API_2 = (env.E2E_API_URL_2 ?? 'http://127.0.0.1:7002').replace(/\/$/, '');
const MAILPIT = (env.E2E_MAILPIT_URL ?? 'http://127.0.0.1:8025').replace(/\/$/, '');
const DB = env.DATABASE_URL;
if (!DB || !/@(localhost|127\.0\.0\.1)[:/]/.test(DB)) {
  console.error('cluster: DATABASE_URL must be set and point at localhost');
  process.exit(1);
}

async function api(base, method, path, { token, body } = {}) {
  const res = await fetch(base + path, {
    method,
    headers: { 'content-type': 'application/json', ...(token ? { authorization: `Bearer ${token}` } : {}) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(`${method} ${base}${path}: ${res.status} ${json.code ?? ''}`.trim());
  return json;
}

async function otp(to, since) {
  const deadline = Date.now() + 30_000;
  while (Date.now() < deadline) {
    const { messages = [] } = await (
      await fetch(`${MAILPIT}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`)
    ).json();
    const fresh = messages.find((m) => new Date(m.Created).getTime() >= since);
    if (fresh) {
      const m = await (await fetch(`${MAILPIT}/api/v1/message/${fresh.ID}`)).json();
      const code = (m.Text ?? '').match(/\b(\d{6})\b/)?.[1];
      if (code) return code;
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`no OTP mail for ${to}`);
}

async function member(base, label) {
  const email = `cluster-${label}+${Date.now()}@boilerplate.test`;
  const since = Date.now() - 1000;
  const { challenge } = await api(base, 'POST', '/v1/auth/email-otp', { body: { email, locale: 'en' } });
  const code = await otp(email, since);
  const { versions } = await api(base, 'GET', '/v1/legal-documents');
  const consent = {
    termsVersion: versions.find((v) => v.type === 'TERMS').version,
    privacyVersion: versions.find((v) => v.type === 'PRIVACY').version,
  };
  const { session } = await api(base, 'POST', '/v1/auth/email-otp/verify', {
    body: {
      challengeId: challenge.challengeId,
      code,
      device: { deviceId: crypto.randomUUID(), platform: 'WEB', deviceName: 'cluster smoke' },
      consent,
    },
  });
  const res = spawnSync(
    'psql',
    [
      DB,
      '-X',
      '-q',
      '-At',
      '-v',
      'ON_ERROR_STOP=1',
      '-c',
      `UPDATE users SET status = 'ACTIVE', name = 'Cluster${label}', time_zone = 'Asia/Ho_Chi_Minh',
         onboarding_completed_at = now() WHERE email = '${email}' RETURNING id`,
    ],
    { encoding: 'utf8' },
  );
  const id = res.stdout.trim().split('\n')[0];
  if (res.status !== 0 || !id) throw new Error(`could not set ${email} ACTIVE: ${res.stderr}`);
  return { token: session.accessToken, id };
}

const a = await member(API_1, 'a');
const b = await member(API_2, 'b');
const ws = await new Promise((res, rej) => {
  const s = new WebSocket(API_2.replace(/^http/, 'ws') + '/v1/realtime', [
    'oxb.realtime.v1',
    `bearer.${b.token}`,
  ]);
  s.addEventListener('open', () => res(s));
  s.addEventListener('error', () => rej(new Error('realtime socket on instance 2 refused')));
});
const frame = new Promise((res) => {
  const timer = setTimeout(() => res(null), 10_000);
  ws.addEventListener('message', (e) => {
    const f = JSON.parse(String(e.data));
    if (f.type === 'messageAdded') {
      clearTimeout(timer);
      res(f);
    }
  });
});
const { conversation } = await api(API_1, 'POST', '/v1/conversations', {
  token: a.token,
  body: { memberId: b.id },
});
const text = `cluster hello ${Date.now()}`;
await api(API_1, 'POST', `/v1/conversations/${conversation.id}/messages`, {
  token: a.token,
  body: { text, clientMessageId: crypto.randomUUID() },
});
const got = await frame;
ws.close();
if (!got || !JSON.stringify(got.data).includes(text)) {
  console.error('cluster: the message sent on instance 1 did not reach the socket on instance 2');
  process.exit(1);
}
console.log(`cluster: ok, message sent on ${API_1} reached the socket on ${API_2}`);
