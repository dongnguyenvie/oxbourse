// OXB-15.39: the Trade page of a fresh deployment showed a blank market selector, no price and an
// empty chart while the order book had levels (XUI-2, XUI-4).
// Plain `node --test`: Node strips the types, so only modules with no `~` import are loaded; the
// views' wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const view = (screen) => read(`app/views/app/trade/${screen}/[symbol]/view.vue`);
const candle = (time) => ({ time, open: 1, high: 1, low: 1, close: 1, volume: 0 });

test('each market selector takes its label from the route, so it is never blank', () => {
  assert.match(view('spot'), /<MarketPicker :symbol="symbol"/);
  assert.match(view('futures'), /<PerpMarketPicker :symbol="symbol"/);
  assert.match(
    read('app/features/futures-trade/components/perp-market-picker.vue'),
    /<span>\{\{ symbol \}\}<\/span>/,
  );
});

test('a market with no trades charts the index candles (XUI-2)', async () => {
  const { loadCandleHistory } = await import('../app/features/chart/chart-history.ts');
  const from = (answers) => async (kind) => answers[kind] ?? [];
  assert.deepEqual(await loadCandleHistory('market', from({ index: [candle(60)] })), {
    kind: 'index',
    candles: [candle(60)],
  });
  assert.deepEqual(await loadCandleHistory('market', from({ market: [candle(60)], index: [candle(0)] })), {
    kind: 'market',
    candles: [candle(60)],
  });
  assert.deepEqual(await loadCandleHistory('market', from({})), { kind: 'market', candles: [] });
  assert.deepEqual(await loadCandleHistory('index', from({ market: [candle(60)] })), {
    kind: 'index',
    candles: [],
  });
});

test('the spot header shows the index price until the market has a last price (XUI-4)', () => {
  assert.match(view('spot'), /formatDecimal\(lastPrice\.value \?\? indexPrice\.value/);
  assert.match(view('spot'), /spotTrade\.indexPrice/);
  assert.match(read('app/features/spot-market/composables/use-index-price.ts'), /`index\.\$\{next\}`/);
});
