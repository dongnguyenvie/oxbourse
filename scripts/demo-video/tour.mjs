#!/usr/bin/env node
/**
 * Starts a local demo stack and records every scene of `steps.json` with Playwright into
 * `docs/media/.frames/`, plus the README screenshots. `build.mjs` turns them into the video.
 */
import { mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright-core';
import { WEB_URL, activate, api, psql, sleep, totp } from './lib.mjs';
import { click, pointer, record, scroll, type } from './recorder.mjs';
import { backfillCandles, createLeads, demoStats, enrolAdmin, startTaker } from './seed.mjs';
import { ROOT, startStack } from './stack.mjs';

const FRAMES = join(ROOT, 'docs/media/.frames');
const SHOTS = join(ROOT, 'docs/media/screenshots');
const MEMBER = { email: 'alex@example.com', password: 'Demo-only-passphrase-1', name: 'Alex' };
const LEAD_PASSWORD = 'Demo-only-passphrase-2';
const USDT = '0192a000-0000-7000-8000-000000000002';
const DESKTOP = { width: 1440, height: 810 };

async function open(page, path) {
  await page.goto(WEB_URL + path, { waitUntil: 'load', timeout: 180_000 });
  await page.waitForLoadState('networkidle', { timeout: 10_000 }).catch(() => {});
  await sleep(1500);
}

/** A navigation through the app's own menu, which skips the full page load. */
async function menu(page, href) {
  await click(page, page.locator(`a[href="${href}"]`).first());
  await page.waitForURL((url) => url.pathname === href, { timeout: 60_000 });
  await sleep(1200);
}

const button = (page, name) => page.getByRole('button', { name, exact: true });
const option = (page, name) => page.getByRole('option', { name, exact: true });
const tab = (page, name) => page.getByRole('tab', { name });

async function screenshot(page, name) {
  await page.evaluate(() => document.getElementById('demo-pointer')?.style.setProperty('display', 'none'));
  await page.screenshot({ path: join(SHOTS, `${name}.jpg`), type: 'jpeg', quality: 82 });
  await page.evaluate(() => document.getElementById('demo-pointer')?.style.removeProperty('display'));
}

async function newPage(browser, options = {}) {
  const context = await browser.newContext({
    viewport: DESKTOP,
    colorScheme: 'dark',
    locale: 'en-US',
    ...options,
  });
  await context.addInitScript(pointer);
  return context.newPage();
}

/** The dev server compiles a page on its first visit: do that before the camera runs. */
async function warmUp(browser) {
  const page = await newPage(browser);
  for (const path of ['/', '/sign-in', '/onboarding', '/admin/sign-in']) await open(page, path);
  await page.context().close();
}

async function memberTour(page, stack, leads) {
  const scene = (id, actions) => record(page, FRAMES, id, actions);

  await open(page, '/');
  await scene('home', async () => {
    await sleep(2800);
    await screenshot(page, 'home');
    await scroll(page, 620, 1500);
    await sleep(1500);
  });

  await open(page, '/sign-in');
  await scene('signup', async () => {
    await click(page, tab(page, 'Create account'));
    await type(page, page.locator('#password-email'), MEMBER.email, 30);
    await type(page, page.locator('#password-secret'), MEMBER.password, 20);
    await click(page, page.locator('form button[type="submit"]').last());
    await page.locator('#onboarding-name').waitFor({ timeout: 60_000 });
    await type(page, page.locator('#onboarding-name'), MEMBER.name);
    await click(page, button(page, 'Continue'));
    await page.waitForURL('**/app/home', { timeout: 60_000 });
    await sleep(1800);
  });
  activate(stack.db, MEMBER.email, MEMBER.name);

  // Compile the member pages off camera.
  for (const path of [
    '/app/trade/spot/BTCUSDT',
    '/app/trade/futures/BTCUSDTPERP',
    '/app/trade/binary/BTCUSDT',
    '/app/copy',
    `/app/copy/${leads[0].portfolioId}`,
    '/app/copy/me',
    '/app/wallet',
  ])
    await open(page, path);

  await open(page, '/app/wallet');
  await scene('faucet', async () => {
    await sleep(500);
    await click(page, button(page, 'Top up (demo)'));
    await click(page, page.locator('#faucet-topup-asset'));
    await click(page, option(page, 'USDT'));
    await type(page, page.locator('#faucet-topup-amount'), '10000');
    await click(page, page.getByRole('dialog').getByRole('button', { name: 'Top up', exact: true }));
    await sleep(2500);
  });

  // The other wallets are funded off camera; the wallet section shows a transfer.
  const { session } = await api('POST', '/v1/auth/password/sign-in', {
    body: {
      email: MEMBER.email,
      password: MEMBER.password,
      device: { deviceId: crypto.randomUUID(), platform: 'WEB' },
    },
  });
  for (const [to, amount] of [
    ['spot', 3000],
    ['futures', 4000],
    ['binary', 1000],
  ])
    await api('POST', '/v1/ledger/transfers', {
      token: session.accessToken,
      body: { assetId: USDT, from: 'funding', to, amount: String(amount * 1e6) },
    });

  await open(page, '/app/trade/spot/BTCUSDT');
  await scene('spot-market', async () => {
    await sleep(1000);
    await page.mouse.move(500, 360, { steps: 30 });
    await sleep(600);
    await page.mouse.move(950, 420, { steps: 30 });
    await sleep(1200);
    await screenshot(page, 'spot');
  });
  await scene('spot-order', async () => {
    await click(page, page.locator('#spot-kind'));
    await click(page, option(page, 'Market'));
    await type(page, page.locator('#spot-quote'), '500', 120);
    await click(page, button(page, 'Buy BTC'));
    await sleep(1500);
  });
  await scene('spot-fill', async () => {
    await scroll(page, 420);
    await click(page, tab(page, 'Trade history'));
    await sleep(2600);
  });

  await open(page, '/app/trade/futures/BTCUSDTPERP');
  await scene('futures-open', async () => {
    await sleep(800);
    await click(page, page.locator('#perp-kind'));
    await click(page, option(page, 'Market'));
    await type(page, page.locator('#perp-qty'), '0.05', 120);
    await click(page, page.getByRole('button', { name: 'Buy / Long BTC' }));
    await sleep(1800);
  });
  await scene('futures-position', async () => {
    await scroll(page, 600);
    await sleep(1500);
    await screenshot(page, 'futures');
    await sleep(2500);
  });
  await scene('futures-close', async () => {
    await click(page, button(page, 'Close').last());
    await sleep(700);
    const dialog = page.getByRole('dialog');
    if (await dialog.isVisible())
      await click(page, dialog.getByRole('button', { name: /close|confirm/i }).first());
    await sleep(2500);
  });

  // A 1-minute round with enough betting time left to stake on camera.
  await open(page, '/app/trade/binary/BTCUSDT');
  const round = await bettingRound(session.accessToken);
  await sleep(1500);
  await scene('binary-stake', async () => {
    await sleep(900);
    await scroll(page, 520);
    await click(page, button(page, '25'));
    await click(page, page.getByRole('button', { name: '▲ Up' }).last());
    await sleep(2200);
    await screenshot(page, 'binary');
  });
  await sleep(Math.max(0, Date.parse(round.settlesAt) - Date.now() - 3500));
  await scene('binary-result', async () => {
    await sleep(6000);
    await scroll(page, 200);
    await sleep(1500);
  });

  demoStats(stack.db, leads);
  await open(page, '/app/copy');
  await scene('copy-board', async () => {
    await sleep(1500);
    await screenshot(page, 'copy-trading');
    await sleep(1000);
    await click(page, page.getByText(leads[0].nickname).first());
    await sleep(1800);
  });
  if (!page.url().includes(leads[0].portfolioId)) await open(page, `/app/copy/${leads[0].portfolioId}`);
  await scene('copy-follow', async () => {
    await click(page, button(page, 'Follow'));
    await type(page, page.locator('#follow-amount'), '2000', 90);
    await click(page, page.getByRole('dialog').getByRole('checkbox').last());
    await click(page, button(page, 'Start copying'));
    await page.waitForURL('**/app/copy/me', { timeout: 30_000 });
    await sleep(1200);
  });
  const lead = await api('POST', '/v1/auth/password/sign-in', {
    body: {
      email: 'lead1@example.com',
      password: LEAD_PASSWORD,
      device: { deviceId: crypto.randomUUID(), platform: 'WEB' },
    },
  });
  await api('POST', '/v1/copy/lead-portfolios/me/orders', {
    token: lead.session.accessToken,
    body: { symbol: 'BTCUSDTPERP', side: 'BUY', type: 'MARKET', quantity: '0.05' },
  });
  await sleep(3000);
  await open(page, '/app/copy/me');
  await scene('copy-mirror', async () => {
    await sleep(1200);
    await click(page, button(page, 'Copied orders').or(tab(page, 'Copied orders')).first());
    await sleep(3500);
  });

  await open(page, '/app/wallet');
  await scene('wallet-balances', async () => {
    await sleep(2800);
    await screenshot(page, 'wallet');
  });
  await scene('wallet-transfer', async () => {
    await click(page, button(page, 'Transfer'));
    await click(page, page.locator('#wallet-transfer-asset'));
    await click(page, option(page, 'USDT'));
    await type(page, page.locator('#wallet-transfer-amount'), '500', 90);
    await click(page, page.getByRole('dialog').getByRole('button', { name: 'Transfer', exact: true }));
    await sleep(2200);
  });
}

async function bettingRound(token) {
  for (;;) {
    const { data } = await api('GET', '/v1/binary/rounds?symbol=BTC-USDT-1M', { token });
    const open = data.find((r) => {
      const left = Date.parse(r.locksAt) - Date.now();
      return r.symbol === 'BTC-USDT-1M' && Date.parse(r.opensAt) <= Date.now() && left > 25_000;
    });
    if (open) return open;
    await sleep(1000);
  }
}

async function adminTour(page, stack, secret) {
  const scene = (id, actions) => record(page, FRAMES, id, actions);
  await open(page, '/admin/sign-in');
  await page.fill('#admin-email', stack.admin.email);
  await page.fill('#admin-password', stack.admin.password);
  await page.click('form button[type="submit"]');
  await page.locator('#admin-code').waitFor();
  await page.fill('#admin-code', totp(secret));
  await page.click('form button[type="submit"]');
  await page.waitForURL((url) => url.pathname === '/admin', { timeout: 60_000 });
  for (const path of ['/admin/withdrawals', '/admin/ledger']) await menu(page, path);

  const memberId = psql(stack.db, `SELECT id FROM users WHERE email = '${MEMBER.email}'`);
  await scene('admin-ledger', async () => {
    await type(page, page.getByLabel('Member ID'), memberId, 8);
    await click(page, button(page, 'Look up'));
    await sleep(2800);
    await screenshot(page, 'admin-ledger');
  });
  await scene('admin-withdrawals', async () => {
    await menu(page, '/admin/withdrawals');
    await sleep(1500);
  });
}

/** A short phone-sized pass over the same account, for the vertical clip. */
async function mobileTour(browser, state) {
  const page = await newPage(browser, {
    viewport: { width: 390, height: 780 },
    deviceScaleFactor: 2,
    isMobile: true,
    hasTouch: true,
    storageState: state,
  });
  const paths = [
    ['mobile-home', '/app/home'],
    ['mobile-spot', '/app/trade/spot/BTCUSDT'],
    ['mobile-binary', '/app/trade/binary/BTCUSDT'],
    ['mobile-wallet', '/app/wallet'],
  ];
  for (const [id, path] of paths) {
    await open(page, path);
    await record(page, FRAMES, id, async () => {
      await sleep(1500);
      await scroll(page, 500, 1400);
      await sleep(900);
    });
    if (id === 'mobile-spot') {
      await open(page, path);
      await screenshot(page, 'mobile-spot');
    }
  }
  await page.context().close();
}

rmSync(FRAMES, { recursive: true, force: true });
mkdirSync(FRAMES, { recursive: true });
mkdirSync(SHOTS, { recursive: true });
console.log('Starting the local stack (fresh database, replay feed, market maker, faucet)...');
const stack = await startStack(join(FRAMES, 'logs'));
let browser;
let stopTaker;
try {
  backfillCandles(stack.db);
  const admin = await enrolAdmin(stack.admin.email, stack.admin.password);
  const leads = await createLeads(stack.db, admin.token, LEAD_PASSWORD);
  demoStats(stack.db, leads);
  stopTaker = await startTaker(stack.db, LEAD_PASSWORD);
  browser = await chromium.launch();
  await warmUp(browser);
  const member = await newPage(browser);
  console.log('Recording the member tour...');
  await memberTour(member, stack, leads);
  const state = await member.context().storageState();
  await member.context().close();
  console.log('Recording the admin tour...');
  // A TOTP code is accepted once: wait for the window after the enrolment's.
  await sleep(31_000 - (Date.now() % 30_000));
  await adminTour(await newPage(browser), stack, admin.secret);
  console.log('Recording the phone clip...');
  await mobileTour(browser, state);
} finally {
  await stopTaker?.();
  await browser?.close();
  await stack.stop();
}
