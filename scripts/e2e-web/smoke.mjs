#!/usr/bin/env node
/**
 * `pnpm e2e:web`: browser smoke of the web app against a running local stack (README.md here).
 *
 * 0. Migrates and seeds the database with `oxb_bin_cli` (sqlx migrations, ENG-400) and starts the Rust
 *    API (`oxb_bin_api`) unless one already answers on `E2E_API_URL` / `PORT`; it is stopped at the end.
 * 1. Visits the public pages signed out.
 * 2. Signs a fresh member in by email OTP, reading the code from Mailpit (so the OTP mail is
 *    really rendered and delivered), then sets the member ACTIVE in SQL (`psql`) to skip onboarding.
 * 3. Signs the seeded admin in with password + TOTP, re-enrolling the authenticator each run
 *    (the enrolment secret is read off the page, the code made here: RFC 6238, SHA-1, 6 digits, 30 s).
 * 4. Visits every page in apps/web/app/pages as the right kind of user.
 *
 * A page fails on: a page error, `Failed to resolve component`, a 5xx response, an API error
 * (`application/problem+json` from `/v1/…`; a placeholder id on a `[param]` page may answer NOT_FOUND), or a member / admin page that
 * lands back on a sign-in page. Exit code 1 when anything failed.
 */
import { spawn, spawnSync } from 'node:child_process';
import { createHmac } from 'node:crypto';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateSync } from 'node:zlib';
import { chromium } from 'playwright-core';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const API_DIR = join(REPO_ROOT, 'apps/rust-api');
const PAGES_DIR = join(REPO_ROOT, 'apps/web/app/pages');

/** apps/rust-api/.env, under the process env (the same precedence the API uses). */
function apiEnv() {
  const env = {};
  try {
    for (const line of readFileSync(join(API_DIR, '.env'), 'utf8').split('\n')) {
      const m = line.match(/^\s*([A-Z0-9_]+)\s*=\s*(.*)\s*$/);
      if (m) env[m[1]] = m[2].replace(/^(['"])(.*)\1$/, '$2');
    }
  } catch {
    // No .env: everything comes from the process env.
  }
  return { ...env, ...process.env };
}

const env = apiEnv();
const WEB_URL = (process.env.E2E_WEB_URL ?? 'http://127.0.0.1:3000').replace(/\/$/, '');
const MAILPIT_URL = (process.env.E2E_MAILPIT_URL ?? 'http://127.0.0.1:8025').replace(/\/$/, '');
const HEADED = process.argv.includes('--headed');
const NAV_TIMEOUT_MS = 60_000;
/** A placeholder for `[id]` / `[code]` / `[theme]` segments. */
const PLACEHOLDER_ID = '00000000-0000-7000-8000-000000000000';
/** What a placeholder id may legitimately answer on a `[param]` page (code or message, e.g. CAMPAIGN_NOT_FOUND). */
const PARAM_ERROR_CODES = /NOT_FOUND/;

/** The current TOTP code of a base32 secret (RFC 6238 defaults, what authenticator apps and the API use). */
function totp(secret, now = Date.now()) {
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  let bits = '';
  for (const c of secret.toUpperCase().replace(/=+$/, '')) {
    const v = alphabet.indexOf(c);
    if (v < 0) throw new Error(`TOTP secret is not base32: ${secret}`);
    bits += v.toString(2).padStart(5, '0');
  }
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(now / 30_000)));
  const mac = createHmac('sha1', key).update(counter).digest();
  const offset = mac[mac.length - 1] & 0xf;
  return String((mac.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

function requireEnv(name) {
  if (!env[name]) throw new Error(`${name} is not set (process env or apps/rust-api/.env).`);
  return env[name];
}

/** Dev databases only: this script rewrites member and admin rows. */
function localDbUrl() {
  const url = requireEnv('DATABASE_URL');
  const parsed = new URL(url);
  if (!['localhost', '127.0.0.1', '::1'].includes(parsed.hostname)) {
    throw new Error(
      `DATABASE_URL points at ${parsed.hostname}; the smoke only runs against a local database.`,
    );
  }
  // `?schema=x` is the API's search_path shorthand; psql takes it as options.
  const schema = parsed.searchParams.get('schema');
  parsed.searchParams.delete('schema');
  if (schema) parsed.searchParams.set('options', `-c search_path=${schema}`);
  return parsed.toString();
}

const literal = (value) => (value === null ? 'NULL' : `'${String(value).replaceAll("'", "''")}'`);

/**
 * Runs one statement with `psql` (on the PATH, from the Postgres client tools); `$1…` are replaced by
 * quoted literals. Returns `{ rows, rowCount }`: the rows of a `RETURNING`, as objects.
 */
async function sql(text, values = []) {
  const statement = text.replace(/\$(\d+)/g, (_, n) => literal(values[Number(n) - 1]));
  const returning = /\bRETURNING\b/i.test(statement);
  const query = returning ? `WITH t AS (${statement}) SELECT row_to_json(t) FROM t` : statement;
  // -q hides the command tag; a plain UPDATE / DELETE keeps it (`UPDATE 1`) for the row count.
  const flags = returning ? ['-X', '-q', '-At'] : ['-X', '-At'];
  const res = spawnSync('psql', [localDbUrl(), ...flags, '-v', 'ON_ERROR_STOP=1', '-c', query], {
    encoding: 'utf8',
  });
  if (res.error) throw new Error(`psql not found (${res.error.message}): install the Postgres client tools`);
  if (res.status !== 0) throw new Error(`psql: ${res.stderr.trim()}`);
  if (!returning)
    return { rows: [], rowCount: Number(/^(?:UPDATE|DELETE) (\d+)$/m.exec(res.stdout)?.[1] ?? 0) };
  const rows = res.stdout
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line));
  return { rows, rowCount: rows.length };
}

// ---------------------------------------------------------------- routes

function pageFiles(dir) {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    return statSync(full).isDirectory() ? pageFiles(full) : name.endsWith('.vue') ? [full] : [];
  });
}

/** `admin/users/[id].vue` → `/admin/users/<placeholder>`; `index.vue` is its folder. */
function routes() {
  return pageFiles(PAGES_DIR)
    .map((file) => {
      const segments = relative(PAGES_DIR, file)
        .replace(/\.vue$/, '')
        .split(sep);
      if (segments.at(-1) === 'index') segments.pop();
      const param = segments.some((s) => /^\[.*\]$/.test(s));
      const path = '/' + segments.map((s) => (/^\[.*\]$/.test(s) ? PLACEHOLDER_ID : s)).join('/');
      const area = segments[0] === 'app' ? 'member' : segments[0] === 'admin' ? 'admin' : 'public';
      return { path, param, area, file: relative(REPO_ROOT, file) };
    })
    .sort((a, b) => a.path.localeCompare(b.path));
}

// ---------------------------------------------------------------- page checks

/** Collects what a page does wrong while it loads; `take()` returns and resets it. */
function watch(page) {
  let problems = [];
  let notes = [];
  page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
  page.on('console', (msg) => {
    const text = msg.text();
    if (/Failed to resolve component/.test(text)) problems.push(`console: ${text.split('\n')[0]}`);
    // "Failed to load resource" repeats a response that is noted below with its URL.
    else if (msg.type() === 'error' && !text.startsWith('Failed to load resource')) {
      notes.push(`console error: ${text.split('\n')[0].slice(0, 200)}`);
    }
  });
  page.on('response', async (response) => {
    const url = response.url();
    const status = response.status();
    if (status >= 500) problems.push(`${status} ${response.request().method()} ${url}`);
    // A 401 from the member session refresh is the signed-out (or admin-only) probe, not a problem.
    else if (status >= 400 && !(status === 401 && url.endsWith('/api/session/refresh'))) {
      notes.push(`${status} ${response.request().method()} ${url}`);
    }
    // An API error is problem+json with a `code` (apperror); the operation is the method and path.
    const api = new URL(url).pathname.match(/\/v1\/.*/)?.[0];
    if (
      !api ||
      status < 400 ||
      status >= 500 ||
      !/problem\+json/.test(response.headers()['content-type'] ?? '')
    )
      return;
    try {
      const body = await response.json();
      const code = body?.code ?? '';
      problems.push({
        api: true,
        code,
        text: `API ${response.request().method()} ${api}: ${status} ${code} ${body?.detail ?? body?.title ?? ''}`.trim(),
      });
    } catch {
      // An aborted request: nothing to read.
    }
  });
  return {
    take() {
      const out = { problems, notes };
      problems = [];
      notes = [];
      return out;
    },
  };
}

async function settle(page) {
  await page.waitForLoadState('networkidle', { timeout: 10_000 }).catch(() => {});
  await page.waitForTimeout(300);
}

async function visit(page, watcher, route) {
  watcher.take();
  let status = 0;
  try {
    const response = await page.goto(WEB_URL + route.path, { waitUntil: 'load', timeout: NAV_TIMEOUT_MS });
    status = response?.status() ?? 0;
    await settle(page);
  } catch (error) {
    return {
      route,
      status,
      landed: page.url(),
      failures: [`navigation: ${error.message.split('\n')[0]}`],
      notes: [],
    };
  }
  const { problems, notes } = watcher.take();
  const failures = [];
  for (const problem of problems) {
    if (typeof problem === 'string') failures.push(problem);
    else if (route.param && PARAM_ERROR_CODES.test(problem.text))
      notes.push(`${problem.text} (placeholder id)`);
    else failures.push(problem.text);
  }
  if (status >= 500) failures.push(`document ${status}`);
  if (status === 404 && !route.param) failures.push('document 404');
  const landed = new URL(page.url()).pathname;
  if (route.area === 'member' && landed.startsWith('/sign-in')) failures.push(`redirected to ${landed}`);
  if (route.area === 'admin' && route.path !== '/admin/sign-in' && landed === '/admin/sign-in') {
    failures.push(`redirected to ${landed}`);
  }
  return { route, status, landed, failures, notes };
}

// ---------------------------------------------------------------- sign-in

async function mailpitCode(to, since) {
  const deadline = Date.now() + 30_000;
  while (Date.now() < deadline) {
    const res = await fetch(`${MAILPIT_URL}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`);
    if (!res.ok) throw new Error(`Mailpit search answered ${res.status} (is Mailpit on ${MAILPIT_URL}?)`);
    const { messages = [] } = await res.json();
    const fresh = messages.find((m) => new Date(m.Created).getTime() >= since);
    if (fresh) {
      const message = await (await fetch(`${MAILPIT_URL}/api/v1/message/${fresh.ID}`)).json();
      const code =
        (message.Text ?? '').match(/\b(\d{6})\b/)?.[1] ?? (message.HTML ?? '').match(/>\s*(\d{6})\s*</)?.[1];
      if (!code) throw new Error(`OTP mail "${message.Subject}" arrived without a 6-digit code.`);
      return { code, subject: message.Subject, from: message.From?.Address };
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`No OTP mail for ${to} in Mailpit after 30 s (SMTP_HOST / SMTP_PORT must point at it).`);
}

async function signInMember(page, email) {
  await page.goto(`${WEB_URL}/sign-in`, { waitUntil: 'load', timeout: NAV_TIMEOUT_MS });
  await settle(page);
  const since = Date.now() - 1000;
  await page.fill('#sign-in-email', email);
  await page.click('form button[type="submit"]');
  const mail = await mailpitCode(email, since);
  const firstSlot = page.locator('input[autocomplete="one-time-code"]').first();
  await firstSlot.waitFor({ timeout: 15_000 });
  await firstSlot.click();
  await page.keyboard.type(mail.code, { delay: 30 });
  await page.waitForURL(
    (url) => !url.pathname.startsWith('/sign-in') || url.pathname === '/sign-in/consent',
    {
      timeout: 30_000,
    },
  );
  await settle(page);
  // A new account accepts the current ToS / Privacy first (ACC-27).
  if (new URL(page.url()).pathname === '/sign-in/consent') {
    for (const box of await page.locator('button[role="checkbox"], input[type="checkbox"]').all())
      await box.click();
    await page.click('button[type="submit"], main button:not([type="button"])');
    await page.waitForURL((url) => !url.pathname.startsWith('/sign-in'), { timeout: 30_000 });
    await settle(page);
  }
  return { mail, landed: new URL(page.url()).pathname };
}

async function signInAdmin(page, email, password) {
  // Re-enrol each run: the secret is only ever shown on the enrolment step.
  const { rows } = await sql(
    `UPDATE admin_accounts SET totp_secret_enc = NULL, totp_pending_enc = NULL, totp_enabled_at = NULL,
       must_change_password = false, failed_attempts = 0, locked_until = NULL
     WHERE email = $1 RETURNING id`,
    [email],
  );
  if (!rows.length)
    throw new Error(`No admin ${email}: run \`pnpm --filter rust-api seed\` with ADMIN_EMAIL set.`);
  await sql('DELETE FROM admin_recovery_codes WHERE admin_id = $1', [rows[0].id]);

  await page.goto(`${WEB_URL}/admin/sign-in`, { waitUntil: 'load', timeout: NAV_TIMEOUT_MS });
  await settle(page);
  await page.fill('#admin-email', email);
  await page.fill('#admin-password', password);
  await page.click('form button[type="submit"]');
  const secretText = page.locator('p.font-mono');
  await secretText.waitFor({ timeout: 15_000 });
  const secret = (await secretText.innerText()).replace(/\s+/g, '');
  const code = totp(secret);
  await page.fill('#admin-code', code);
  await page.click('form button[type="submit"]');
  // First enrolment shows the recovery codes once: tick "saved", then continue.
  const saved = page.locator('button[role="checkbox"], input[type="checkbox"]').first();
  await saved.waitFor({ timeout: 15_000 });
  await saved.click();
  await page.locator('label:has(button[role="checkbox"]) + button').click();
  await page.waitForURL((url) => url.pathname.startsWith('/admin') && url.pathname !== '/admin/sign-in', {
    timeout: 30_000,
  });
  await settle(page);
  return { landed: new URL(page.url()).pathname };
}

// ---------------------------------------------------------------- REST flow

const API_URL = (env.E2E_API_URL ?? `http://127.0.0.1:${env.PORT ?? 7001}`).replace(/\/$/, '');

/** One call to the API; throws with the problem+json `code` on a 4xx / 5xx. */
async function api(method, path, { token, body } = {}) {
  const res = await fetch(API_URL + path, {
    method,
    headers: {
      'content-type': 'application/json',
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await res.json().catch(() => ({}));
  if (!res.ok)
    throw new Error(`${method} ${path}: ${res.status} ${json.code ?? ''} ${json.detail ?? ''}`.trim());
  return json;
}

/** Email OTP through Mailpit, consent, then ACTIVE in SQL (what onboarding sets). Returns { token, id, email }. */
async function apiMember(label, { name }) {
  const email = `smoke-${label}+${Date.now()}@boilerplate.test`;
  const since = Date.now() - 1000;
  const { challenge } = await api('POST', '/v1/auth/email-otp', { body: { email, locale: 'en' } });
  const { code } = await mailpitCode(email, since);
  const device = { deviceId: crypto.randomUUID(), platform: 'WEB', deviceName: 'e2e smoke' };
  // A new account accepts the current ToS / Privacy in the verify call (ACC-27).
  const { versions } = await api('GET', '/v1/legal-documents');
  const consent = {
    termsVersion: versions.find((v) => v.type === 'TERMS').version,
    privacyVersion: versions.find((v) => v.type === 'PRIVACY').version,
  };
  const { session } = await api('POST', '/v1/auth/email-otp/verify', {
    body: { challengeId: challenge.challengeId, code, device, consent },
  });
  const set = await sql(
    `UPDATE users SET status = 'ACTIVE', name = $2, time_zone = 'Asia/Ho_Chi_Minh',
       onboarding_completed_at = now() WHERE email = $1 RETURNING id`,
    [email, name],
  );
  if (set.rowCount !== 1) throw new Error(`Could not set ${email} ACTIVE.`);
  return { token: session.accessToken, id: set.rows[0].id, email };
}

/** Next `type` frame on a WebSocket (browser-style subprotocol auth), or null after `ms`. */
function waitFor(ws, type, ms = 10_000) {
  return new Promise((resolveFrame) => {
    const timer = setTimeout(() => resolveFrame(null), ms);
    ws.addEventListener('message', function onMessage(event) {
      const frame = JSON.parse(String(event.data));
      if (frame.type !== type) return;
      clearTimeout(timer);
      ws.removeEventListener('message', onMessage);
      resolveFrame(frame);
    });
  });
}

/** A solid grey PNG of `size` x `size` px (the API wants a smallest side of 320). */
function solidPng(size) {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (buf) => {
    let c = 0xffffffff;
    for (const byte of buf) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc(body), body.length + 4);
    return out;
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr.set([8, 2, 0, 0, 0], 8); // 8-bit RGB
  const row = Buffer.concat([Buffer.from([0]), Buffer.alloc(size * 3, 128)]);
  const raw = Buffer.concat(Array.from({ length: size }, () => row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/**
 * Two members through the REST API: A finds B in the member directory and opens a conversation, a chat
 * message A to B arrives on B's socket, /v1/me and a support request answer.
 * Returns the steps it covered; throws on the first thing that fails.
 */
async function restFlow() {
  const steps = [];
  const a = await apiMember('a', { name: 'SmokeA' });
  const b = await apiMember('b', { name: 'SmokeB' });
  steps.push(`two members signed in by email OTP and set ACTIVE (${a.email}, ${b.email})`);

  const wsUrl = API_URL.replace(/^http/, 'ws') + '/v1/realtime';
  const open = (token) =>
    new Promise((res, rej) => {
      const ws = new WebSocket(wsUrl, ['oxb.realtime.v1', `bearer.${token}`]);
      ws.addEventListener('open', () => res(ws));
      ws.addEventListener('error', () => rej(new Error('realtime socket refused')));
    });
  const wsA = await open(a.token);
  const wsB = await open(b.token);
  try {
    const members = await api('GET', '/v1/members?first=50', { token: a.token });
    if (!(members.data ?? []).some((m) => m.id === b.id))
      throw new Error('GET /v1/members does not list the other active member');
    steps.push('member directory lists the other member');

    const { conversation } = await api('POST', '/v1/conversations', {
      token: a.token,
      body: { memberId: b.id },
    });
    const conversationId = conversation?.id;
    if (!conversationId) throw new Error(`No conversation opened: ${JSON.stringify(conversation)}`);

    const added = waitFor(wsB, 'messageAdded');
    const text = `hello from the smoke ${Date.now()}`;
    await api('POST', `/v1/conversations/${conversationId}/messages`, {
      token: a.token,
      body: { text, clientMessageId: crypto.randomUUID() },
    });
    const frame = await added;
    if (!frame) throw new Error('messageAdded did not reach B over /v1/realtime');
    steps.push(
      `chat message A to B delivered in realtime (${JSON.stringify(frame.data).includes(text) ? 'text matches' : 'text not in frame'})`,
    );
    const history = await api('GET', `/v1/conversations/${conversationId}/messages?first=10`, {
      token: b.token,
    });
    if (!JSON.stringify(history).includes(text)) throw new Error('Sent message missing from the history');

    await api('GET', '/v1/me', { token: a.token });
    steps.push('settings: /v1/me answers');
    await api('POST', '/v1/support-requests', {
      token: a.token,
      body: { category: 'FEEDBACK', message: 'e2e smoke support request', platform: 'WEB', locale: 'en' },
    });
    steps.push('support request submitted');

    // Gallery upload: presign, PUT the bytes, confirm, then the photo is listed.
    const png = solidPng(320);
    const upload = await api('POST', '/v1/photos/uploads', {
      token: a.token,
      body: { contentType: 'image/png', sizeBytes: png.length },
    });
    const put = await fetch(upload.url, {
      method: 'PUT',
      headers: upload.headers ?? { 'Content-Type': 'image/png' },
      body: png,
    });
    if (!put.ok)
      throw new Error(
        `photo PUT to the presigned URL: ${put.status} ${JSON.stringify(upload.headers) + (await put.text()).replace(/\s+/g, ' ').slice(0, 300)}`,
      );
    await api('POST', '/v1/photos', {
      token: a.token,
      body: { uploadId: upload.uploadId, width: 320, height: 320 },
    });
    const mine = await api('GET', '/v1/photos', { token: a.token });
    if (!(mine.data ?? mine.photos ?? []).length)
      throw new Error('Confirmed photo missing from GET /v1/photos');
    steps.push('gallery: photo uploaded, confirmed and listed');

    // Safety: A reports a third member (which also blocks) and blocks B.
    const c = await apiMember('c', { name: 'SmokeC' });
    await api('POST', '/v1/safety/reports', {
      token: a.token,
      body: { userId: c.id, reason: 'SPAM_SCAM', context: 'PROFILE' },
    });
    await api('POST', '/v1/safety/blocks', { token: a.token, body: { userId: b.id } });
    const after = await api('GET', '/v1/members?first=50', { token: a.token });
    if ((after.data ?? []).some((m) => m.id === b.id || m.id === c.id))
      throw new Error('A still lists a blocked or reported member in the directory');
    steps.push('safety: report and block accepted, both hidden from the directory');
  } finally {
    wsA.close();
    wsB.close();
  }
  return steps;
}

// ---------------------------------------------------------------- run

function report(label, results) {
  console.log(`\n${label}`);
  for (const r of results) {
    const mark = r.failures.length ? '✗' : '✓';
    const where =
      r.landed && new URL(r.landed, WEB_URL).pathname !== r.route.path
        ? ` → ${new URL(r.landed, WEB_URL).pathname}`
        : '';
    console.log(`  ${mark} ${r.route.path} [${r.status}]${where}`);
    for (const f of r.failures) console.log(`      ✗ ${f}`);
    for (const n of r.notes) console.log(`      · ${n}`);
  }
}

// ---------------------------------------------------------------- API

/** `pnpm --filter rust-api <script>` in the foreground; throws when it fails. */
function rustApi(script) {
  const res = spawnSync('pnpm', ['--filter', 'rust-api', script], { cwd: REPO_ROOT, env, stdio: 'inherit' });
  if (res.status !== 0) throw new Error(`pnpm --filter rust-api ${script} failed (${res.status}).`);
}

/** The HTTP status of `GET <API_URL><path>`, or 0 when nothing answers. */
async function probe(path) {
  try {
    return (await fetch(API_URL + path, { signal: AbortSignal.timeout(2_000) })).status;
  } catch {
    return 0;
  }
}

/**
 * Migrates and seeds (`oxb_bin_cli migrate up`, `oxb_bin_cli seed`), then starts `oxb_bin_api` when no
 * API answers yet and waits for `/readyz`. Returns a stop function (a no-op for an API already running).
 */
async function startApi() {
  rustApi('db:migrate');
  rustApi('seed');
  if ((await probe('/healthz')) === 200) {
    console.log(`API already running on ${API_URL}`);
    return () => {};
  }
  console.log(`Starting oxb_bin_api on ${API_URL} (cargo run)...`);
  const child = spawn('cargo', ['run', '-q', '-p', 'oxb_bin_api'], {
    cwd: API_DIR,
    env,
    stdio: ['ignore', 'inherit', 'inherit'],
  });
  let exited = null;
  child.on('exit', (code) => (exited = code ?? -1));
  const deadline = Date.now() + 600_000; // a first cargo build is slow
  while ((await probe('/readyz')) !== 200) {
    if (exited !== null) throw new Error(`oxb_bin_api exited (${exited}) before /readyz answered.`);
    if (Date.now() > deadline) {
      child.kill('SIGTERM');
      throw new Error(`oxb_bin_api did not answer ${API_URL}/readyz in time.`);
    }
    await new Promise((r) => setTimeout(r, 1_000));
  }
  return () => {
    if (exited === null) child.kill('SIGTERM');
  };
}

async function main() {
  const all = routes();
  const adminEmail = requireEnv('ADMIN_EMAIL').trim().toLowerCase();
  const adminPassword = requireEnv('ADMIN_PASSWORD');
  const stopApi = await startApi();
  try {
    await smoke(all, adminEmail, adminPassword);
  } finally {
    stopApi();
  }
}

async function smoke(all, adminEmail, adminPassword) {
  const browser = await chromium.launch({ headless: !HEADED });
  const results = [];
  const steps = [];
  try {
    // Signed out: public pages (sign-in and onboarding included; they redirect as designed).
    const anon = await browser.newPage();
    const anonWatch = watch(anon);
    const publicResults = [];
    for (const route of all.filter((r) => r.area === 'public'))
      publicResults.push(await visit(anon, anonWatch, route));
    report('Public pages (signed out)', publicResults);
    results.push(...publicResults);

    // Member: email OTP, then ACTIVE in SQL.
    const member = await (await browser.newContext()).newPage();
    const memberWatch = watch(member);
    const email = `smoke-member+${Date.now()}@boilerplate.test`;
    const signedIn = await signInMember(member, email);
    steps.push(
      `member OTP mail delivered: "${signedIn.mail.subject}" from ${signedIn.mail.from} to ${email}`,
    );
    steps.push(`member signed in, landed on ${signedIn.landed}`);
    // What onboarding would have set: the status, the name and the time zone.
    const activated = await sql(
      `UPDATE users SET status = 'ACTIVE', name = 'Smoke', time_zone = 'Asia/Ho_Chi_Minh',
         onboarding_completed_at = now() WHERE email = $1`,
      [email],
    );
    if (activated.rowCount !== 1)
      throw new Error(`Could not set ${email} ACTIVE (${activated.rowCount} rows).`);
    steps.push('member set ACTIVE (with a name) in SQL');
    memberWatch.take();
    const memberResults = [];
    for (const route of all.filter((r) => r.area === 'member'))
      memberResults.push(await visit(member, memberWatch, route));
    report(`Member pages (${email})`, memberResults);
    results.push(...memberResults);

    steps.push(...(await restFlow()));

    // Admin: password + TOTP.
    const admin = await (await browser.newContext()).newPage();
    const adminWatch = watch(admin);
    const adminIn = await signInAdmin(admin, adminEmail, adminPassword);
    steps.push(`admin ${adminEmail} signed in with TOTP, landed on ${adminIn.landed}`);
    adminWatch.take();
    const adminResults = [];
    for (const route of all.filter((r) => r.area === 'admin'))
      adminResults.push(await visit(admin, adminWatch, route));
    report(`Admin pages (${adminEmail})`, adminResults);
    results.push(...adminResults);
  } finally {
    await browser.close();
  }

  const failed = results.filter((r) => r.failures.length);
  console.log('\nSign-in');
  for (const s of steps) console.log(`  ✓ ${s}`);
  console.log(`\n${results.length} pages visited, ${failed.length} failed.`);
  if (failed.length) process.exitCode = 1;
}

main().catch((error) => {
  console.error(`\ne2e:web aborted: ${error.message}`);
  process.exitCode = 1;
});
