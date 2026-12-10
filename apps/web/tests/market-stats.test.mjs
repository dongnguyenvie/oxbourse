// OXB-15.42: the 24h figures of the public market list reach the Home rows, both trade headers and
// the futures market picker (XUI-29, SPT-31, FUT-24).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../app/${path}`, import.meta.url), 'utf8');

test('a 24h change reads with its sign and direction, and nothing for an untraded market', async () => {
  const { formatChangePct } = await import('../app/shared/utils/change-pct.ts');
  assert.deepEqual(formatChangePct('10.00'), { label: '+10.00%', direction: 'up' });
  assert.deepEqual(formatChangePct('-3.08'), { label: '-3.08%', direction: 'down' });
  assert.deepEqual(formatChangePct('0.00'), { label: '0.00%', direction: 'flat' });
  assert.equal(formatChangePct(null), null);
});

test('the lists and headers read stats24h from the market list', () => {
  assert.match(read('features/spot-trade/components/market-row.vue'), /market\.stats24h\?\.priceChangePct/);
  assert.match(
    read('features/futures-trade/components/perp-market-picker.vue'),
    /m\.stats24h\?\.priceChangePct/,
  );
  for (const screen of ['spot', 'futures'])
    assert.match(
      read(`views/app/trade/${screen}/[symbol]/view.vue`),
      /<MarketStats24h :stats="market\.stats24h"/,
    );
});
