// XUI-7, MKD-25 (OXB-15.17, OXB-15.32): a ticker frame carries the last price as a tick count, so
// the screens show it scaled by the market's tick size, never the bare count (the 100x price).
// Plain `node --test`: Node strips the types, so only modules with no `~` import are loaded; the
// composable's wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const decimal = () => import('../app/features/spot-market/decimal.ts');

test('a tick count scaled by the tick size is the decimal price (XUI-7)', async () => {
  const { scaleCount } = await decimal();
  assert.equal(scaleCount('6512345', '0.01'), '65123.45');
  assert.equal(scaleCount('6512345', '0.010'), '65123.450');
  assert.equal(scaleCount(42n, '1'), '42');
  assert.equal(scaleCount('7', '0.5'), '3.5');
});

test('the ticker scales its frame by the market tick size (MKD-25)', () => {
  const ticker = read('app/features/spot-market/composables/use-ticker.ts');
  assert.match(ticker, /export function useTicker\(symbol: Ref<string>, scale: Ref<MarketScale>\)/);
  assert.match(ticker, /scaleCount\(lastTicks\.value, scale\.value\.tickSize\)/);
  for (const view of ['spot', 'futures'])
    assert.match(read(`app/views/app/trade/${view}/[symbol]/view.vue`), /useTicker\(.+, scale\);/, view);
});
