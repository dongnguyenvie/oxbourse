// XUI-23 (OXB-15.18): the futures screen's chart source, nav entry, open orders, idempotency keys
// and refusal copy. Plain `node --test`: Node strips the types, so only modules with no `~` import
// are loaded; the screen's wiring is read from the source.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const rules = () => import('../app/features/futures-trade/futures-rules.ts');

test('the chart draws the index candles of the underlying (MKD-30)', async () => {
  const { indexSymbolOf } = await rules();
  assert.equal(indexSymbolOf('BTCUSDTPERP', 'BTC', 'USDT'), 'BTCUSDT');
  assert.equal(indexSymbolOf('BTCUSDTPERP', 'BTC', null), 'BTCUSDT');
  assert.match(
    read('app/views/app/trade/futures/[symbol]/view.vue'),
    /<CandleChart :symbol="indexSymbol" kind="index" \/>/,
  );
});

test('index and trade candles have their own streams (MKD-25)', async () => {
  const { candleStreamName } = await import('../app/features/chart/chart-types.ts');
  assert.equal(candleStreamName('BTCUSDT', '1m', 'index'), 'candles.index.BTCUSDT.1m');
  assert.equal(candleStreamName('BTCUSDT', '1m', 'market'), 'candles.BTCUSDT.1m');
  assert.match(
    read('app/features/chart/composables/use-candle-feed.ts'),
    /candleStreamName\(source\.symbol\(\), source\.interval\(\), kind\)/,
  );
  assert.match(read('app/views/app/trade/binary/[symbol]/view.vue'), /<CandleChart[^>]*kind="index"/);
  assert.match(read('app/views/app/trade/spot/[symbol]/view.vue'), /<CandleChart :symbol="symbol" \/>/);
});

test('the open orders are listed and can be cancelled, untriggered ones included', async () => {
  const { isCancellable } = await rules();
  for (const s of ['UNTRIGGERED', 'PENDING', 'NEW', 'PARTIALLY_FILLED'])
    assert.equal(isCancellable(s), true, s);
  for (const s of ['FILLED', 'CANCELED', 'EXPIRED', 'REJECTED']) assert.equal(isCancellable(s), false, s);
  assert.ok(
    existsSync(new URL('../app/features/futures-trade/components/futures-open-orders.vue', import.meta.url)),
  );
  const calls = read('app/features/futures-trade/composables/use-futures-open-orders.ts');
  for (const op of ['listFuturesOpenOrders(', 'cancelFuturesOrder(', 'cancelAllFuturesOrders('])
    assert.ok(calls.includes(op), op);
});

test('the member nav links the futures screen (XUI-1)', async () => {
  const { APP_NAV } = await import('../app/core/navigation/routes.ts');
  const futures = APP_NAV.find((item) => item.to === '/app/trade/futures/BTCUSDTPERP');
  assert.ok(futures);
  assert.equal(futures.match, '/app/trade/futures');
});

test('an idempotency key follows its body and is renewed on request (XAP-2)', async () => {
  const { createAttemptKey } = await rules();
  let n = 0;
  const attempt = createAttemptKey(() => `k${++n}`);
  const first = attempt.keyFor({ quantity: '1' });
  assert.equal(attempt.keyFor({ quantity: '1' }), first, 'a retry keeps the key');
  const edited = attempt.keyFor({ quantity: '2' });
  assert.notEqual(edited, first, 'an edited body gets a new key');
  attempt.renew();
  assert.notEqual(attempt.keyFor({ quantity: '2' }), edited);
});

test('a rejected order is not reported as sent', async () => {
  const { rejectReasonKey } = await rules();
  assert.equal(rejectReasonKey('no_liquidity'), 'no_liquidity');
  assert.equal(rejectReasonKey(null), 'unknown');
  assert.match(
    read('app/features/futures-trade/components/futures-order-form.vue'),
    /order\.status === 'REJECTED'/,
  );
});

test('every futures refusal has its own text in EN and VI (ENG-96)', () => {
  const codes = [
    'INSUFFICIENT_FUNDS',
    'INSUFFICIENT_MARGIN',
    'LEVERAGE_TOO_HIGH',
    'NO_MARK_PRICE',
    'WOULD_IMMEDIATELY_TRIGGER',
    'MARKET_REDUCE_ONLY',
    'REDUCE_ONLY_REJECTED',
    'MARGIN_TYPE_LOCKED',
    'MARGIN_TYPE_CROSS',
    'NO_POSITION',
    'ORDER_NOT_OPEN',
    'VALIDATION_FAILED',
    'INVALID_TICK',
    'INVALID_LOT',
    'MIN_NOTIONAL',
    'PRICE_BAND',
    'MARKET_HALTED',
    'UNKNOWN_SYMBOL',
    'ENGINE_BUSY',
    'ENGINE_UNAVAILABLE',
    'IDEMPOTENCY_CONFLICT',
  ];
  for (const locale of ['en', 'vi']) {
    const { futuresTrade, nav } = JSON.parse(read(`i18n/locales/${locale}.json`));
    for (const code of codes) assert.ok(futuresTrade.errors[code], `${locale} ${code}`);
    assert.ok(nav.app.futures, `${locale} nav.app.futures`);
  }
});

test('mark price and the wallet update live (XUI-8)', () => {
  const live = read('app/features/futures-trade/composables/use-futures-live.ts');
  assert.match(live, /`mark\.\$\{next\}`/);
  assert.match(live, /useRealtimeEvent\('positions'/);
  assert.match(read('app/views/app/trade/futures/[symbol]/view.vue'), /useFuturesLive\(/);
});
