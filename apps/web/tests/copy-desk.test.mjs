// XUI-20, XUI-21 (OXB-15.19): the lead desk and my copies. Plain `node --test`: Node strips the
// types, so only modules with no `~` import are loaded; the screens' wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const desk = (path) => read(`app/features/copy-desk/${path}`);
const rules = () => import('../app/features/copy-desk/lead-rules.ts');

test('a position PnL is a decimal string, never read as minor units (XUI-7)', async () => {
  const { decimalTrend } = await rules();
  assert.equal(decimalTrend('12.345'), 'up');
  assert.equal(decimalTrend('-0.5'), 'down');
  assert.equal(decimalTrend('0.000000'), 'flat');
  assert.equal(decimalTrend(null), 'flat');
  const panel = desk('components/lead-trading-panel.vue');
  assert.doesNotMatch(panel, /\b(usdt|trend)\(p\.unrealizedPnl/);
  assert.match(panel, /decimalTrend\(p\.unrealizedPnl\)/);
});

test('a member can apply as a lead trader from the web (XUI-21)', () => {
  assert.match(desk('composables/use-apply-lead.ts'), /await applyLeadTrader\(/);
  assert.match(desk('components/lead-desk-panel.vue'), /<LeadApplyForm/);
});

test('copy actions answer a failure, they neither throw nor return a boolean (ENG-302)', () => {
  for (const file of ['use-my-copies', 'use-lead-desk', 'use-follow'])
    assert.doesNotMatch(desk(`composables/${file}.ts`), /Promise<boolean>/, file);
  const copies = desk('composables/use-my-copies.ts');
  for (const name of ['moreShares', 'showMirrors'])
    assert.match(copies, new RegExp(`function ${name}\\([^)]*\\): Promise<ApiFailure \\| null>`), name);
});

test('the earned total covers every page of profit shares (XUI-21)', async () => {
  const { allPages } = await rules();
  const pages = {
    first: { data: [1, 2], pageInfo: { hasNextPage: true, endCursor: 'second' } },
    second: { data: [3], pageInfo: { hasNextPage: false, endCursor: null } },
  };
  assert.deepEqual(await allPages(async (after) => pages[after ?? 'first']), [1, 2, 3]);
  assert.match(desk('composables/use-lead-desk.ts'), /allPages\(/);
});

test('copy panels show text, not API values; the lead tables have headers (XUI-20, XUI-21)', async () => {
  const { stopReasonKey } = await rules();
  assert.equal(stopReasonKey('max_loss'), 'max_loss');
  assert.equal(stopReasonKey('something_new'), 'unknown');
  const panel = desk('components/lead-trading-panel.vue');
  assert.doesNotMatch(panel, /\{\{ p\.direction|\{\{ o\.type| o\.type \}\}/);
  assert.equal(panel.match(/<thead/g)?.length, 2);
  for (const locale of ['en', 'vi']) {
    const { copyDesk } = JSON.parse(read(`i18n/locales/${locale}.json`));
    for (const key of ['LIMIT', 'MARKET', 'STOP_MARKET', 'STOP_LIMIT', 'TAKE_PROFIT', 'STOP_LOSS'])
      assert.ok(copyDesk.orderType[key], `${locale} orderType.${key}`);
    for (const key of ['LONG', 'SHORT', 'FLAT']) assert.ok(copyDesk.positionDirection[key]);
    for (const key of ['max_loss', 'unknown']) assert.ok(copyDesk.stopReason[key]);
  }
});
