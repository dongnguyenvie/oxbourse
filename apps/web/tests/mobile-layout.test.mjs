// XUI-30 (OXB-15.44): the phone layout. Amounts read at the asset's display decimals, lists that
// are tables on a wide screen become cards below `sm`, and the tab bar holds five cells at most.
// Plain `node --test`: Node strips the types, so only modules with no `~` import are loaded; the
// markup is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const messages = (lang) => JSON.parse(read(`i18n/locales/${lang}.json`));
const format = () => import('../app/shared/utils/format-amount.ts');

test('an amount shows at most the asset display decimals, cut toward zero (XUI-30)', async () => {
  const { formatAssetAmount, displayDecimals } = await format();
  // the iPhone bug: 1 ETH at the ledger scale of 18 read 1.000000000000000000
  assert.equal(formatAssetAmount(10n ** 18n, 18, 'ETH'), '1.00');
  assert.equal(formatAssetAmount(1_234_567_891_234_567_891n, 18, 'ETH'), '1.234567');
  assert.equal(formatAssetAmount('1234567891234', 6, 'USDT'), '1,234,567.89');
  assert.equal(formatAssetAmount(9_999_999n, 6, 'USDT'), '9.99', 'cut, never rounded up');
  assert.equal(formatAssetAmount(150_000_000n, 8, 'BTC'), '1.50');
  assert.equal(formatAssetAmount(0n, 18, 'ETH'), '0.00');
  assert.equal(formatAssetAmount(5n, 18, 'ETH'), '<0.000001', 'dust never reads 0.00');
  assert.equal(displayDecimals('ETH', 18), 6);
  assert.equal(displayDecimals('usdt', 6), 2);
  assert.equal(displayDecimals('NEW', 18), 8, 'an unlisted asset shows up to 8');
  assert.equal(displayDecimals('NEW', 4), 4, 'never more than the scale');
});

test('formatAmount trims trailing zeros down to the minimum and groups thousands', async () => {
  const { formatAmount } = await format();
  assert.equal(formatAmount(1_500_000n, 6), '1.50');
  assert.equal(formatAmount(1_500_000n, 6, { minDecimals: 0 }), '1.5');
  assert.equal(formatAmount(1_000_000n, 6, { minDecimals: 0 }), '1');
  assert.equal(formatAmount(-123_456_789_000n, 6, { decimals: 2 }), '-123,456.78');
  assert.equal(formatAmount(1_234_000_000n, 6, { grouped: false }), '1234.00');
  assert.equal(formatAmount(7n, 0), '7');
});

test('formatDecimal reads an API decimal string without floats', async () => {
  const { formatDecimal } = await format();
  assert.equal(formatDecimal('97123.40'), '97,123.4');
  assert.equal(formatDecimal('97123.4567', { decimals: 2 }), '97,123.45');
  assert.equal(formatDecimal('3', { decimals: 2, minDecimals: 2 }), '3.00');
  assert.equal(formatDecimal('-0.5'), '-0.5');
  assert.equal(formatDecimal(null), '–');
  assert.equal(formatDecimal('abc'), '–');
});

test('the wallet estimate values every balance in USDT at the last price (XUI-30)', async () => {
  const { estimateValue, valueInQuote } = await format();
  assert.equal(valueInQuote(10n ** 18n, 18, '3500.5', 6), 3_500_500_000n);
  assert.equal(valueInQuote(50_000_000n, 8, '97000', 6), 48_500_000_000n);
  assert.equal(valueInQuote(1n, 18, null, 6), null);
  const quote = { code: 'USDT', scale: 6 };
  const prices = { eth: '2000', btc: '100000' };
  const holdings = [
    { assetId: 'usdt', code: 'USDT', scale: 6, minor: 1_000_000_000n },
    { assetId: 'eth', code: 'ETH', scale: 18, minor: 2n * 10n ** 18n },
    { assetId: 'btc', code: 'BTC', scale: 8, minor: 1_000_000n },
  ];
  assert.deepEqual(
    estimateValue(holdings, quote, (id) => prices[id]),
    { minor: 1_000_000_000n + 4_000_000_000n + 1_000_000_000n, partial: false },
  );
  const noPrice = estimateValue(holdings, quote, (id) => (id === 'eth' ? prices.eth : null));
  assert.equal(noPrice.partial, true, 'a holding without a price marks the total as partial');
  assert.equal(noPrice.minor, 5_000_000_000n);
  assert.deepEqual(
    estimateValue([], quote, () => null),
    { minor: 0n, partial: false },
  );
});

test('the wallet reads balances at display decimals and shows the estimate', () => {
  const wallet = read('app/features/wallet/composables/use-wallet.ts');
  assert.match(wallet, /formatAssetAmount\(available, asset\.scale, asset\.code\)/);
  assert.doesNotMatch(wallet, /toDisplay\(/);
  const view = read('app/views/app/wallet/view.vue');
  assert.match(view, /data-testid="wallet-estimate"/);
  assert.match(view, /estimateValue\(/);
  // the actions are one grid row under the title, not a wrapping row beside it
  assert.match(view, /grid auto-cols-fr grid-flow-col[^"]*" data-testid="wallet-actions"/);
});

/** Each phone list: its card list hides from `sm` up, its table shows only from `sm` up. */
const RESPONSIVE_LISTS = {
  'app/features/wallet/components/wallet-balances.vue': ['balance-cards', 'balance-table'],
  'app/features/wallet/components/wallet-withdrawals.vue': ['withdrawal-cards', 'withdrawal-table'],
  'app/features/binary/components/binary-order-list.vue': ['order-cards', 'orders'],
  'app/features/futures-positions/components/futures-positions-table.vue': ['position-cards', null],
  'app/features/futures-trade/components/futures-open-orders.vue': ['order-cards', null],
  'app/features/spot-trade/components/spot-orders-tabs.vue': ['open-cards', null],
};

test('every wide list switches to cards below sm (XUI-30)', () => {
  const shared = read('app/shared/components/mobile-card-list.vue');
  assert.match(shared, /<ul class="[^"]*\bsm:hidden\b/, 'the shared card list hides from sm up');
  for (const [file, [cards, table]] of Object.entries(RESPONSIVE_LISTS)) {
    const source = read(file);
    const list = new RegExp(`<MobileCardList\\b(?:[^>]|=>)*?data-testid="${cards}"`);
    assert.match(source, list, `${file}: cards come from the shared list`);
    assert.doesNotMatch(source, /<ul\b/, `${file}: no card markup of its own`);
    assert.match(source, /class="hidden [^"]*\bsm:(block|table)\b/, `${file}: table shown only from sm up`);
    if (table) assert.match(source, new RegExp(`data-testid="${table}"`), `${file}: table kept`);
  }
});

test('the binary screen opens on the book the member uses, a choice winning (XUI-13)', async () => {
  const { openingBook } = await import('../app/features/binary/binary-book.ts');
  assert.equal(openingBook(null, 1n), 'real');
  assert.equal(openingBook(null, 0n), 'paper');
  assert.equal(openingBook('paper', 1n), 'paper');
  assert.equal(openingBook('real', 0n), 'real');
  assert.equal(openingBook('junk', 0n), 'paper');
});

test('the binary account bar names the mode once', () => {
  const bar = read('app/features/binary/components/binary-account-bar.vue');
  assert.equal(bar.match(/<Badge\b/g).length, 1);
  assert.doesNotMatch(bar, /BINARY_BOOKS/);
  for (const lang of ['en', 'vi']) {
    const { switchTo } = messages(lang).binary.mode;
    assert.ok(switchTo.paper && switchTo.real, lang);
  }
});

test('the volume series puts no tag on the price axis', () => {
  const chart = read('app/features/chart/components/candle-chart.vue');
  assert.match(chart, /priceScaleId: 'volume',[^}]*lastValueVisible: false/);
});

test('an open stake says what it waits for instead of a dash placeholder', () => {
  const source = read('app/features/binary/components/binary-order-list.vue');
  assert.match(source, /binary\.orders\.awaitingOpen/);
  assert.match(source, /binary\.orders\.awaitingClose/);
  assert.doesNotMatch(source, /formatPrice\(order\.openPrice\) \}\} → \{\{ formatPrice\(order\.closePrice\)/);
  for (const lang of ['en', 'vi']) {
    assert.ok(messages(lang).binary.orders.awaitingOpen, lang);
    assert.ok(messages(lang).binary.orders.awaitingClose, lang);
  }
});

test('the tab bar has five cells at most; More holds the rest (XUI-30, WSH-32)', async () => {
  const { APP_NAV, APP_TABS, APP_MORE } = await import('../app/core/navigation/routes.ts');
  assert.ok(APP_TABS.length + 1 <= 5, 'four tabs and More');
  assert.deepEqual(
    APP_TABS.map((item) => item.labelKey),
    ['nav.app.home', 'nav.app.trade', 'nav.app.futures', 'nav.app.wallet'],
  );
  assert.deepEqual(
    [...APP_TABS, ...APP_MORE].map((i) => i.labelKey).sort(),
    APP_NAV.map((i) => i.labelKey).sort(),
    'every app screen is in the bar or in More',
  );
  for (const key of ['nav.app.binary', 'nav.app.copy', 'nav.app.settings'])
    assert.ok(
      APP_MORE.some((item) => item.labelKey === key),
      key,
    );
  const bar = read('app/shell/app-tab-bar.vue');
  assert.match(bar, /grid h-16 grid-cols-5/);
  assert.match(bar, /v-for="item in APP_TABS"/);
  assert.match(bar, /<SheetContent side="bottom"/);
  assert.match(bar, /truncate/, 'a long label never wraps to two lines');
  for (const lang of ['en', 'vi']) {
    const nav = messages(lang).nav.app;
    assert.ok(nav.more && nav.moreDescription, lang);
    for (const item of APP_TABS) {
      const label = nav[item.labelKey.split('.').at(-1)];
      assert.ok(label.length <= 12, `${lang} ${item.labelKey} "${label}" fits a fifth of 375 px`);
    }
  }
});

test('the faucet limit error reads at display decimals on screen (XUI-25, XUI-30)', async () => {
  const { limitParams } = await import('../app/features/faucet/faucet-rules.ts');
  const { formatAssetAmount } = await format();
  assert.deepEqual(limitParams({ limit: '1000000000', remaining: '2500000' }, 6, 'USDT', formatAssetAmount), {
    limit: '1,000.00 USDT',
    remaining: '2.50 USDT',
  });
  assert.match(read('app/features/faucet/components/faucet-topup-dialog.vue'), /formatAssetAmount\)/);
});

test('More is active only on the screens it holds', async () => {
  const { APP_MORE } = await import('../app/core/navigation/routes.ts');
  const activeOn = (path) =>
    APP_MORE.some((item) => {
      const base = item.match ?? item.to;
      return path === base || path.startsWith(`${base}/`);
    });
  assert.equal(activeOn('/app/trade/spot/BTCUSDT'), false);
  assert.equal(activeOn('/app/wallet'), false);
  assert.equal(activeOn('/app/trade/binary/ETHUSDT'), true);
  assert.equal(activeOn('/app/copy/me'), true);
  assert.equal(activeOn('/app/settings/data'), true);
});
