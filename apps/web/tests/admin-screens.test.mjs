// XAD-21, XAD-22, XAD-32, XAD-35 (OXB-15.21): the admin exchange pages. Plain `node --test`: Node
// strips the types, so only modules with no `~` import are loaded; wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const messages = (lang) => JSON.parse(read(`i18n/locales/${lang}.json`));

test('the validation refusals have admin copy (ENG-96, XAD-35)', () => {
  for (const lang of ['en', 'vi'])
    for (const code of ['VALIDATION_FAILED', 'INVALID_REQUEST'])
      assert.ok(messages(lang).admin.errors[code], `${lang} ${code}`);
});

test('a round price keeps every digit of its decimal string (EXC-12)', async () => {
  const { formatDecimal } = await import('../app/features/admin-binary/composables/binary-money.ts');
  assert.equal(formatDecimal('12345678901234567.890100'), '12345678901234567.8901');
  assert.equal(formatDecimal('65000.00'), '65000');
  assert.equal(formatDecimal('65000'), '65000');
  assert.doesNotMatch(read('app/views/admin/binary/view.vue'), /Number\(row\./);
});

test('each binary load keeps its own failure (XAD-35)', () => {
  const source = read('app/features/admin-binary/composables/use-binary-admin.ts');
  for (const name of ['symbolsFailure', 'roundsFailure', 'poolFailure', 'saveFailure'])
    assert.ok(source.includes(`${name}.value = result.failure`), name);
});

test('the faucet never guesses a scale and asks before pausing (XAD-35)', () => {
  const view = read('app/views/admin/faucet/view.vue');
  assert.doesNotMatch(view, /\?\? 0\)/);
  assert.match(view, /<Table v-if="scales">/);
  assert.match(view, /<AdminConfirmDialog/);
  assert.match(view, /pauseFailure/);
});

test('the console reads markets and assets through admin operations (ENG-431)', () => {
  for (const file of [
    'app/features/admin-markets/composables/use-admin-markets.ts',
    'app/features/admin-futures-risk/composables/use-risk-markets.ts',
    'app/features/admin-futures-risk/admin-futures-risk-types.ts',
  ])
    assert.doesNotMatch(read(file), /__generated__\/member/, file);
});

test('hedge positions have one key per side and show their margin type (XAD-32)', () => {
  const tab = read('app/views/admin/futures-risk/positions-tab.vue');
  assert.match(tab, /\$\{r\.position\.positionSide\}/);
  assert.match(tab, /r\.position\.marginType/);
});

test('the market-maker kill switch is on the markets page (XAD-22)', () => {
  assert.match(read('app/views/admin/markets/view.vue'), /<AdminMarketsMmBot \/>/);
  const calls = read('app/features/admin-markets/composables/use-mm-bot.ts');
  for (const op of ['adminGetMmBot()', 'adminStopMmBot()', 'adminStartMmBot()'])
    assert.ok(calls.includes(op), op);
});
