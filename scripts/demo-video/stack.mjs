/**
 * The local stack of a recording: a fresh database, the single-process exchange with the replay
 * feed, the market-maker bot and the demo faucet, and the web dev server. `stop()` ends both
 * processes and drops the database. Every secret is made here and dies with the run.
 */
import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { mkdirSync, openSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { API_URL, WEB_URL, psql, sleep } from './lib.mjs';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const API_DIR = join(ROOT, 'apps/rust-api');
/** A local Postgres whose user may create databases; the default is docker-compose.dev.yml. */
const SERVER_URL =
  process.env.DEMO_DATABASE_URL ?? 'postgresql://user:password@localhost:5432/oxbourse?sslmode=disable';

async function answers(url) {
  try {
    return (await fetch(url, { signal: AbortSignal.timeout(60_000) })).ok;
  } catch {
    return false;
  }
}

async function waitFor(url, child, what) {
  const deadline = Date.now() + 900_000; // a first cargo build is slow
  while (!(await answers(url))) {
    if (child.exitCode !== null) throw new Error(`${what} exited (${child.exitCode}); see its log.`);
    if (Date.now() > deadline) throw new Error(`${what} did not answer ${url} in time.`);
    await sleep(1000);
  }
}

export async function startStack(logDir) {
  const server = new URL(SERVER_URL);
  if (!['localhost', '127.0.0.1', '[::1]'].includes(server.hostname))
    throw new Error(`The demo only runs against a local database, not ${server.hostname}.`);
  if ((await answers(`${API_URL}/healthz`)) || (await answers(WEB_URL)))
    throw new Error(`Stop what is running on ${API_URL} and ${WEB_URL}: the demo starts its own stack.`);

  const name = `oxbourse_demo_${Date.now()}`;
  psql(SERVER_URL, `CREATE DATABASE ${name}`);
  const db = new URL(SERVER_URL);
  db.pathname = `/${name}`;

  const admin = { email: 'admin@oxbourse.example.com', password: randomBytes(12).toString('hex') };
  const env = {
    ...process.env,
    DATABASE_URL: db.toString(),
    PORT: '7001',
    APP_ENV: 'development',
    NODE_ENV: 'development',
    LOG_FORMAT: 'json',
    DEPLOY_MODE: 'single',
    EVENTLOG_DRIVER: 'memory',
    CACHE_DRIVER: 'memory',
    PUBSUB_DRIVER: 'memory',
    QUEUE_DRIVER: 'memory',
    TRADING_MODE: 'paper',
    ENGINE_SHARDS: 'BTCUSDT=0,ETHUSDT=0,BTCUSDTPERP=0,ETHUSDTPERP=0',
    MM_ENABLED: 'true',
    MM_MEMBER_ID: '0192a000-0000-7000-8000-0000000000aa',
    MM_SYMBOLS: 'BTCUSDT,ETHUSDT,BTCUSDTPERP,ETHUSDTPERP',
    MM_LEVELS: '10',
    MM_SIZE: '0.25',
    MM_MAX_INVENTORY: '10',
    MM_MAX_ORDERS_PER_SEC: '100',
    MARKET_FEED: 'replay',
    MARKET_REPLAY_FILE: join(API_DIR, 'crates/infra/feeds/fixtures/demo.jsonl'),
    DEMO_FAUCET_ENABLED: 'true',
    AUTH_PASSWORD_ENABLED: 'true',
    AUTH_EMAIL_CODE_ENABLED: 'false',
    APP_ENCRYPTION_KEY: randomBytes(32).toString('base64'),
    CORS_ALLOWED_ORIGINS: WEB_URL,
    PUBLIC_WEB_URL: WEB_URL,
    ADMIN_EMAIL: admin.email,
    ADMIN_PASSWORD: admin.password,
    NUXT_PUBLIC_API_ENDPOINT: 'localhost:7001',
    NUXT_PUBLIC_USE_SSL: 'false',
  };

  mkdirSync(logDir, { recursive: true });
  const children = [];
  const start = (log, command, args, cwd, extra = {}) => {
    const out = openSync(join(logDir, log), 'w');
    const child = spawn(command, args, {
      cwd,
      env: { ...env, ...extra },
      detached: true,
      stdio: ['ignore', out, out],
    });
    children.push(child);
    return child;
  };
  const stop = async () => {
    for (const child of children)
      if (child.exitCode === null) {
        try {
          process.kill(-child.pid, 'SIGTERM');
        } catch {
          // Already gone.
        }
      }
    await sleep(8000);
    psql(SERVER_URL, `DROP DATABASE IF EXISTS ${name} WITH (FORCE)`);
  };

  try {
    for (const command of [['migrate', 'up'], ['seed']]) {
      const res = spawnSync('cargo', ['run', '-q', '-p', 'oxb_bin_cli', '--', ...command], {
        cwd: API_DIR,
        env,
        stdio: ['ignore', 'ignore', 'inherit'],
      });
      if (res.status !== 0) throw new Error(`oxb_bin_cli ${command.join(' ')} failed.`);
    }
    const exchange = start(
      'exchange.log',
      'cargo',
      ['run', '-q', '-p', 'oxb_bin_single', '--', '--mm-bot'],
      API_DIR,
    );
    await waitFor(`${API_URL}/healthz`, exchange, 'oxb_bin_single');
    // The dev server reads PORT too: give it its own.
    const web = start('web.log', 'pnpm', ['--filter', 'web', 'dev'], ROOT, { PORT: new URL(WEB_URL).port });
    await waitFor(WEB_URL, web, 'The web dev server');
  } catch (error) {
    await stop();
    throw error;
  }
  return { db: db.toString(), admin, stop };
}
