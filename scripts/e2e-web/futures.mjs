#!/usr/bin/env node
/**
 * `node scripts/e2e-web/futures.mjs`: the futures order form and the close dialog against a running
 * local stack (OXB-16.5; prerequisites in README.md here, plus the demo faucet, the replayed feed
 * and the market-maker bot of scripts/demo-api.sh so BTCUSDTPERP has a mark price and a book).
 *
 * Per viewport (desktop, phone) and locale (EN, VI), as a fresh member funded through the demo
 * faucet: the quote breakdown, 100 % sizing and the quoted size in the quantity box, a market order,
 * a refused close (nothing left to close), and a real close of the open position. Exit code 1 on
 * the first failing scenario. It writes to a local database only (it refuses a remote one).
 */
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const env = process.env;
const WEB = (env.E2E_WEB_URL ?? 'http://127.0.0.1:3000').replace(/\/$/, '');
const API = (env.E2E_API_URL ?? `http://127.0.0.1:${env.PORT ?? 7001}`).replace(/\/$/, '');
const SYMBOL = 'BTCUSDTPERP';
const PASSWORD = 'E2e-Futures-Pass-123!';
const messages = {
  en: JSON.parse(readFileSync(join(ROOT, 'apps/web/i18n/locales/en.json'), 'utf8')),
  vi: JSON.parse(readFileSync(join(ROOT, 'apps/web/i18n/locales/vi.json'), 'utf8')),
};
const text = (locale, path) => path.split('.').reduce((o, k) => o?.[k], messages[locale]);

if (!/(localhost|127\.0\.0\.1)/.test(env.DATABASE_URL ?? '')) {
  throw new Error('DATABASE_URL must be a local database.');
}

function sql(query) {
  const url = env.DATABASE_URL.replace(/\?.*$/, '');
  const res = spawnSync('psql', [url, '-X', '-At', '-v', 'ON_ERROR_STOP=1', '-c', query], {
    encoding: 'utf8',
  });
  if (res.error || res.status !== 0) throw new Error(`psql: ${res.error?.message ?? res.stderr}`);
  return res.stdout.trim();
}

async function openPositions(token) {
  const res = await api('GET', '/v1/futures/positions', { token });
  return (res.positions ?? res.data ?? []).filter(
    (p) => p.symbol === SYMBOL && Number(p.size ?? p.quantity ?? 0) !== 0,
  );
}

async function until(check, what, ms = 20_000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await check()) return;
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`timed out: ${what}`);
}

/** A market order through the REST API, for the setup and the clean-up of a scenario. */
async function restOrder(token, body) {
  return api('POST', '/v1/futures/orders', {
    token,
    key: crypto.randomUUID(),
    body: { symbol: SYMBOL, type: 'MARKET', ...body },
  });
}

/** Opens 0.01 long and returns the answer: a complete order the scenarios fabricate answers from. */
async function openLong(token) {
  const { order } = await restOrder(token, { side: 'BUY', quantity: '0.01' });
  await until(async () => (await openPositions(token)).length > 0, 'the position to open');
  return order;
}

async function flatten(token) {
  for (let attempt = 0; attempt < 8; attempt++) {
    const open = await openPositions(token);
    if (open.length === 0) return;
    for (const p of open) {
      await restOrder(token, {
        side: p.direction === 'LONG' ? 'SELL' : 'BUY',
        quantity: p.quantity,
        reduceOnly: true,
      }).catch(() => {});
    }
    await new Promise((r) => setTimeout(r, 1500));
  }
  throw new Error('the position did not close');
}

const json = (status, body) => ({
  status,
  contentType: status >= 400 ? 'application/problem+json' : 'application/json',
  body: JSON.stringify(body),
});
const ORDERS = '**/v1/futures/orders';

async function api(method, path, { token, body, key } = {}) {
  const res = await fetch(API + path, {
    method,
    headers: {
      'content-type': 'application/json',
      ...(token ? { authorization: `Bearer ${token}` } : {}),
      ...(key ? { 'idempotency-key': key } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  const raw = await res.text();
  if (!res.ok) throw new Error(`${method} ${path} ${res.status} ${raw.slice(0, 300)}`);
  return raw ? JSON.parse(raw) : {};
}

/** A member who can trade: signed up, ACTIVE, 2 000 USDT in the futures wallet. */
async function fundedMember(label) {
  const email = `fut-${label}-${Date.now()}@oxbourse.test`;
  const { versions } = await api('GET', '/v1/legal-documents');
  const { session } = await api('POST', '/v1/auth/password/sign-up', {
    body: {
      email,
      password: PASSWORD,
      device: { deviceId: crypto.randomUUID(), platform: 'WEB', deviceName: 'e2e futures' },
      consent: {
        termsVersion: versions.find((v) => v.type === 'TERMS').version,
        privacyVersion: versions.find((v) => v.type === 'PRIVACY').version,
      },
    },
  });
  sql(
    `UPDATE users SET status = 'ACTIVE', name = 'FuturesE2E', time_zone = 'Asia/Ho_Chi_Minh',
       onboarding_completed_at = now() WHERE email = '${email}'`,
  );
  const token = session.accessToken;
  const faucet = await api('GET', '/v1/faucet', { token });
  const usdt = faucet.assets.find((a) => a.asset === 'USDT');
  await api('POST', '/v1/faucet/topups', {
    token,
    key: crypto.randomUUID(),
    body: { asset: 'USDT', amount: '2000000000' },
  });
  await api('POST', '/v1/ledger/transfers', {
    token,
    key: crypto.randomUUID(),
    body: { assetId: usdt.assetId, amount: '2000000000', from: 'funding', to: 'futures' },
  });
  return { email, token };
}

async function signIn(page, locale, email) {
  await page.goto(`${WEB}/sign-in`, { waitUntil: 'load' });
  await page.fill('#password-email', email);
  await page.fill('#password-secret', PASSWORD);
  await page.click('form button[type="submit"]');
  await page.waitForURL((u) => !u.pathname.includes('/sign-in') || u.pathname.includes('consent'), {
    timeout: 30_000,
  });
}

const failures = [];
let currentPage = null;
async function scenario(name, fn) {
  // E2E_ONLY=<text> runs the scenarios whose name contains it (to repeat one)
  if (env.E2E_ONLY && !name.includes(env.E2E_ONLY)) return;
  // E2E_REPEAT=<n> repeats it n times in this session (it stops at the first failure)
  const times = env.E2E_ONLY ? Number(env.E2E_REPEAT ?? 1) : 1;
  try {
    for (let i = 1; i <= times; i += 1) {
      try {
        await fn();
      } catch (error) {
        if (times > 1) error.message = `run ${i} of ${times}: ${error.message}`;
        throw error;
      }
    }
    console.log(`  ✓ ${name}${times > 1 ? ` (x${times})` : ''}`);
  } catch (error) {
    failures.push(name);
    if (env.E2E_SHOTS)
      await currentPage?.screenshot({ path: join(env.E2E_SHOTS, `${Date.now()}.png`) }).catch(() => {});
    console.log(`  ✗ ${name}\n      ${String(error.message).split('\n')[0]}`);
  }
}

const browser = await chromium.launch();
// one member for every run: sign-ups are rate limited per address, and each scenario ends flat
const member = await fundedMember('all');
const viewports = { desktop: { width: 1280, height: 900 }, phone: { width: 390, height: 844 } };
try {
  for (const locale of ['en', 'vi']) {
    for (const [vp, size] of Object.entries(viewports)) {
      console.log(`\n${locale.toUpperCase()} ${vp}`);
      const context = await browser.newContext({
        viewport: size,
        locale: locale === 'vi' ? 'vi-VN' : 'en-US',
      });
      await context.addCookies([{ name: 'hf_locale', value: locale, url: WEB }]);
      const page = await context.newPage();
      currentPage = page;
      const problems = [];
      let expectServerError = false;
      page.on('pageerror', (e) => problems.push(`pageerror ${e.message}`));
      page.on('response', (r) => {
        if (r.status() >= 500 && !expectServerError) problems.push(`${r.status()} ${r.url()}`);
      });
      await signIn(page, locale, member.email);
      await page.goto(`${WEB}/app/trade/futures/${SYMBOL}`, { waitUntil: 'load' });
      const form = page.locator('#futures-order-form');
      // a phone keeps the form in a sheet the Buy / Sell bar opens (XUI-14)
      const opensForm = async () => {
        if (vp === 'phone' && !(await form.isVisible()))
          await page.locator('.mobile-bar button').first().click();
        await form.waitFor({ state: 'visible', timeout: 30_000 });
      };
      await page.locator('.area-fm, .mobile-bar').first().waitFor({ state: 'attached', timeout: 30_000 });
      await opensForm();
      const total = text(locale, 'futuresTrade.form.quote.total');
      const submit = form.locator('button[type="submit"]');

      await scenario('the quote breakdown follows a typed quantity', async () => {
        await opensForm();
        await form.locator('#perp-qty').fill('0.01');
        await page.getByText(total, { exact: true }).waitFor({ timeout: 15_000 });
        await page
          .getByText(text(locale, 'futuresTrade.form.quote.initialMargin'), { exact: true })
          .waitFor();
        await page.waitForFunction(
          () => !document.querySelector('#futures-order-form button[type="submit"]')?.disabled,
          null,
          { timeout: 15_000 },
        );
      });

      await scenario('100 % shows the quoted size and can be sent', async () => {
        await opensForm();
        const slider = form.locator('[role="slider"]').last();
        await slider.focus();
        await page.keyboard.press('End');
        await page.waitForFunction(() => Number(document.querySelector('#perp-qty')?.value) > 0.01, null, {
          timeout: 15_000,
        });
        await page.getByText(total, { exact: true }).waitFor({ timeout: 15_000 });
        if (await submit.isDisabled()) throw new Error('submit is disabled at 100 %');
      });

      await scenario('a market order is placed with the quoted size', async () => {
        await opensForm();
        await form.locator('#perp-kind').click();
        await page
          .getByRole('option', { name: text(locale, 'futuresTrade.form.kind.MARKET'), exact: true })
          .click();
        await form.locator('#perp-qty').fill('0.01');
        await page.waitForFunction(
          () => !document.querySelector('#futures-order-form button[type="submit"]')?.disabled,
          null,
          { timeout: 15_000 },
        );
        await submit.click();
        await until(
          async () => (await openPositions(member.token)).length > 0,
          'the position after a market order',
        );
      });

      await scenario('closing the position at market reports the outcome', async () => {
        await page
          .getByRole('button', { name: text(locale, 'futuresPositions.close.action'), exact: true })
          .first()
          .click();
        const dialog = page.getByRole('dialog');
        await dialog.waitFor({ timeout: 15_000 });
        await dialog
          .getByRole('button', { name: text(locale, 'futuresPositions.close.confirm'), exact: true })
          .click();
        // the dialog closes on FILLED or WAITING; a REJECTED / PARTIAL stays open with its reason
        await dialog.waitFor({ state: 'hidden', timeout: 20_000 });
        await until(
          async () => (await openPositions(member.token)).length === 0,
          'the position closed after a FILLED close',
        );
      });

      // ---- controlled answers: the browser logic against rejected, partial, lost and stale replies
      const openDialog = async () => {
        await page.reload({ waitUntil: 'load' });
        await page
          .getByRole('button', { name: text(locale, 'futuresPositions.close.action'), exact: true })
          .first()
          .click();
        const dialog = page.getByRole('dialog');
        await dialog.waitFor({ timeout: 15_000 });
        return dialog;
      };
      const openDialogNoReload = async () => {
        await page
          .getByRole('button', { name: text(locale, 'futuresPositions.close.action'), exact: true })
          .first()
          .click();
        const dialog = page.getByRole('dialog');
        await dialog.waitFor({ timeout: 15_000 });
        return dialog;
      };
      const confirmName = (key) => text(locale, `futuresPositions.close.${key}`);
      const outcomeText = (kind) =>
        text(locale, `futuresPositions.close.outcome.${kind}`).split('{')[0].trim();

      for (const [kind, answer, staysOpen] of [
        ['REJECTED', { status: 'REJECTED', rejectReason: 'no_liquidity', executedQuantity: '0' }, true],
        ['PARTIAL', { status: 'PARTIALLY_FILLED', executedQuantity: '0.004' }, true],
        ['NOT_CLOSED', { status: 'EXPIRED', executedQuantity: '0' }, true],
        ['WAITING', { status: 'PENDING', executedQuantity: '0' }, false],
      ]) {
        await scenario(`a ${kind} close answer is reported and the position stays open`, async () => {
          const template = await openLong(member.token);
          try {
            await page.route(ORDERS, (route) =>
              route.request().method() === 'POST'
                ? route.fulfill(
                    json(200, { order: { ...template, reduceOnly: true, side: 'SELL', ...answer } }),
                  )
                : route.continue(),
            );
            const dialog = await openDialog();
            await dialog.getByRole('button', { name: confirmName('confirm'), exact: true }).click();
            if (staysOpen) {
              await dialog
                .getByRole('alert')
                .filter({ hasText: outcomeText(kind) })
                .waitFor({ timeout: 10_000 });
            } else {
              await dialog.waitFor({ state: 'hidden', timeout: 10_000 });
            }
            if ((await openPositions(member.token)).length === 0)
              throw new Error('the position was closed by a fake answer');
          } finally {
            await page.unroute(ORDERS);
            // a fake answer left an unresolved attempt in the page; a reload drops it
            await flatten(member.token);
          }
        });
      }

      await scenario(
        'a close without an answer is retried with the same key and body, and closes once',
        async () => {
          await openLong(member.token);
          const seen = [];
          try {
            await page.route(ORDERS, async (route) => {
              const request = route.request();
              if (request.method() !== 'POST') return route.continue();
              seen.push({ key: request.headers()['idempotency-key'], body: request.postData() });
              // the first attempt gets no answer (the position stays open, so the retry is visible)
              if (seen.length === 1) return route.abort('connectionreset');
              const response = await route.fetch();
              const answer = await response.text();
              seen.at(-1).answer = answer;
              return route.fulfill({ response, body: answer });
            });
            const dialog = await openDialog();
            await dialog.getByRole('button', { name: confirmName('confirm'), exact: true }).click();
            await dialog.getByText(confirmName('unknown')).waitFor({ timeout: 10_000 });
            // reopened, it says a close is already on its way and offers a check, not a new close
            await page.keyboard.press('Escape');
            await dialog.waitFor({ state: 'hidden', timeout: 10_000 });
            const again = await openDialogNoReload();
            await again.getByText(confirmName('inProgress')).waitFor({ timeout: 10_000 });
            await again.getByRole('button', { name: confirmName('checkAgain'), exact: true }).click();
            await until(
              async () => seen.length >= 2 && seen[1].answer !== undefined,
              'the retry was answered',
            );
            if (seen.length !== 2) throw new Error(`expected 2 close requests, saw ${seen.length}`);
            if (seen[0].key !== seen[1].key) throw new Error('the retry used another Idempotency-Key');
            if (seen[0].body !== seen[1].body) throw new Error('the retry sent another body');
            // the demo book is thin: a market close may find no liquidity and expire. Either answer
            // is told truthfully: filled closes the dialog and the position, expired keeps both
            const status = JSON.parse(seen[1].answer).order?.status;
            if (status === 'FILLED') {
              await again.waitFor({ state: 'hidden', timeout: 15_000 });
              await until(
                async () => (await openPositions(member.token)).length === 0,
                'the position closed once',
              );
            } else if (status === 'EXPIRED') {
              await again.getByText(outcomeText('NOT_CLOSED')).waitFor({ timeout: 15_000 });
              if ((await openPositions(member.token)).length !== 1)
                throw new Error('an expired close changed the position');
            } else {
              throw new Error(`the retried close ended as ${status}`);
            }
          } finally {
            await page.unroute(ORDERS);
            await flatten(member.token).catch(() => {});
          }
        },
      );

      await scenario('a failed preview blocks the order and offers a retry', async () => {
        await page.reload({ waitUntil: 'load' });
        await opensForm();
        const previewUrl = '**/v1/futures/orders/preview';
        await page.route(previewUrl, (route) =>
          route.fulfill(json(500, { title: 'Internal', status: 500, code: 'INTERNAL_ERROR' })),
        );
        expectServerError = true;
        try {
          await form.locator('#perp-qty').fill('0.02');
          await page.getByText(text(locale, 'futuresTrade.form.quote.failed')).waitFor({ timeout: 15_000 });
          if (!(await submit.isDisabled())) throw new Error('the order can be sent without a quote');
        } finally {
          await page.unroute(previewUrl);
          expectServerError = false;
        }
        await page.getByRole('button', { name: text(locale, 'futuresTrade.form.quote.retry') }).click();
        await page.getByText(total, { exact: true }).waitFor({ timeout: 15_000 });
        await page.waitForFunction(
          () => !document.querySelector('#futures-order-form button[type="submit"]')?.disabled,
          null,
          { timeout: 15_000 },
        );
      });

      await scenario('a slow answer for an old draft never replaces the newest quote', async () => {
        await page.reload({ waitUntil: 'load' });
        await opensForm();
        const totalOf = async () =>
          (
            await page.getByText(total, { exact: true }).locator('xpath=following-sibling::dd[1]').innerText()
          ).trim();
        // a typed price stops the form following the market, so the quotes are comparable
        await form.locator('#perp-price').fill(await form.locator('#perp-price').inputValue());
        await form.locator('#perp-qty').fill('0.02');
        await page.getByText(total, { exact: true }).waitFor({ timeout: 15_000 });
        await page.waitForTimeout(1500);
        const wanted = await totalOf();
        const previewUrl = '**/v1/futures/orders/preview';
        await page.route(previewUrl, async (route) => {
          const body = route.request().postData() ?? '';
          // the answer for 0.01 comes late, after the one for 0.02
          if (body.includes('"quantity":"0.01"')) await new Promise((r) => setTimeout(r, 4000));
          await route.continue();
        });
        try {
          await form.locator('#perp-qty').fill('0.01');
          await page.waitForTimeout(600);
          await form.locator('#perp-qty').fill('0.02');
          await page.waitForTimeout(6000);
          const shown = await totalOf();
          if (shown !== wanted) throw new Error(`the quote shows ${shown}, the newest draft is ${wanted}`);
        } finally {
          await page.unroute(previewUrl);
        }
      });

      await scenario(
        'a leverage change that went through is reported when the order is refused',
        async () => {
          await page.reload({ waitUntil: 'load' });
          await opensForm();
          const refuse = (route) =>
            route.request().method() === 'POST'
              ? route.fulfill(
                  json(422, {
                    title: 'Unprocessable',
                    status: 422,
                    code: 'INSUFFICIENT_MARGIN',
                    detail: 'no',
                  }),
                )
              : route.continue();
          await page.route(ORDERS, refuse);
          try {
            await form.locator('#perp-qty').fill('0.01');
            const leverage = form.locator('[role="slider"]').first();
            await leverage.focus();
            await page.keyboard.press('ArrowLeft');
            await page.getByText(total, { exact: true }).waitFor({ timeout: 15_000 });
            await page.waitForFunction(
              () => !document.querySelector('#futures-order-form button[type="submit"]')?.disabled,
              null,
              { timeout: 15_000 },
            );
            await submit.click();
            await form
              .getByText(text(locale, 'futuresTrade.form.leverageKept').split('{')[0].trim())
              .waitFor({ timeout: 15_000 });
          } finally {
            await page.unroute(ORDERS);
          }
        },
      );

      if (problems.length) {
        failures.push(`${locale} ${vp}: ${problems[0]}`);
        console.log(`  ✗ page problems: ${problems.slice(0, 3).join(' | ')}`);
      }
      await context.close();
    }
  }
} finally {
  await browser.close();
}
if (failures.length) {
  console.log(`\nfutures e2e: ${failures.length} failed`);
  process.exit(1);
}
console.log('\nfutures e2e: ok');
