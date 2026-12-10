// XUI-24, XUI-25 (OXB-15.20): the withdraw address book, live balances, faucet limits in coins,
// linked labels and the history states. Plain `node --test`: Node strips the types, so only
// modules with no `~` import are loaded; the screen's wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const messages = (lang) => JSON.parse(read(`i18n/locales/${lang}.json`));

test('the wallet screen has the address book with every whitelist operation (XUI-24)', () => {
  assert.match(read('app/views/app/wallet/view.vue'), /<WalletAddressBook /);
  const calls = read('app/features/wallet/composables/use-withdraw-addresses.ts');
  for (const op of [
    'listWithdrawAddresses()',
    'setWithdrawWhitelist(',
    'addWithdrawAddress(',
    'removeWithdrawAddress(',
  ])
    assert.ok(calls.includes(op), op);
  const panel = read('app/features/wallet/components/wallet-address-book.vue');
  assert.match(panel, /STEP_UP_REQUIRED/);
  assert.match(panel, /<WalletStepUpCode/);
  for (const lang of ['en', 'vi'])
    for (const code of ['ADDRESS_EXISTS', 'WHITELIST_FULL'])
      assert.ok(messages(lang).wallet.errors[code], `${lang} ${code}`);
});

test('an address is checked before sending and is usable only from usableAt (WAL-29)', async () => {
  const { isWalletAddress, isUsableAddress } = await import('../app/features/wallet/wallet-rules.ts');
  assert.equal(isWalletAddress(` 0x${'a'.repeat(40)} `), true);
  assert.equal(isWalletAddress(`0x${'a'.repeat(39)}`), false);
  assert.equal(isWalletAddress('a'.repeat(42)), false);
  const at = '2026-12-10T00:00:00Z';
  assert.equal(isUsableAddress(at, Date.parse(at) - 1), false);
  assert.equal(isUsableAddress(at, Date.parse(at)), true);
});

test('the wallet reloads on the balances frame and after a reconnect (XUI-8)', () => {
  assert.match(
    read('app/views/app/wallet/view.vue'),
    /useRealtimeEvent\(\s*'balances',\s*\(\) => void wallet\.refresh\(\),/,
  );
});

test('only the newest of two overlapping reloads is applied', async () => {
  const { createLatest } = await import('../app/features/wallet/wallet-rules.ts');
  const latest = createLatest();
  const first = latest.start();
  assert.equal(first(), true);
  const second = latest.start();
  assert.equal(first(), false);
  assert.equal(second(), true);
});

test('the faucet limits read in coins at the asset scale (XUI-25)', async () => {
  const { isOverPerRequest, limitParams } = await import('../app/features/faucet/faucet-rules.ts');
  assert.equal(isOverPerRequest(1_000_000_001n, '1000000000'), true);
  assert.equal(isOverPerRequest(1_000_000_000n, '1000000000'), false);
  assert.deepEqual(limitParams({ limit: '1000000000', remaining: '2500000' }, 6, 'USDT'), {
    limit: '1000.000000 USDT',
    remaining: '2.500000 USDT',
  });
  assert.deepEqual(limitParams({}, 6, 'USDT'), { limit: '—', remaining: '—' });
  for (const lang of ['en', 'vi'])
    assert.doesNotMatch(messages(lang).faucet.errors.FAUCET_LIMIT_EXCEEDED, /smallest units|đơn vị nhỏ nhất/);
  assert.match(read('app/features/faucet/composables/use-faucet-topup.ts'), /overLimit\(/);
});

test('the per-top-up cap and the daily cap have their own message (FCT-10)', async () => {
  const { limitKind } = await import('../app/features/faucet/faucet-rules.ts');
  // the per-top-up refusal carries perRequestMax as its limit; the daily one the daily cap
  assert.equal(limitKind({ limit: '10000000000', remaining: '10000000000' }, '10000000000'), 'perRequest');
  assert.equal(limitKind({ limit: '50000000000', remaining: '2000000000' }, '10000000000'), 'daily');
  for (const lang of ['en', 'vi']) {
    const errors = messages(lang).faucet.errors;
    assert.match(errors.perRequestExceeded, /\{limit\}/, lang);
    assert.doesNotMatch(errors.perRequestExceeded, /\{remaining\}/, lang);
    assert.match(errors.FAUCET_LIMIT_EXCEEDED, /\{limit\}[\s\S]*\{remaining\}/, lang);
  }
  assert.match(
    read('app/features/faucet/components/faucet-topup-dialog.vue'),
    /t\('faucet\.errors\.perRequestExceeded', coins\)/,
  );
});

test('the faucet shows what is left today, refuses above it and fills the most allowed (FCT-25)', async () => {
  const { limitKind, maxTopup, overLimit } = await import('../app/features/faucet/faucet-rules.ts');
  const caps = { perRequestMax: '100', dailyMax: '500' };
  assert.equal(overLimit(100n, caps, '400'), null);
  assert.deepEqual(overLimit(101n, caps, '400'), { limitType: 'perRequest', limit: '100', remaining: '400' });
  assert.deepEqual(overLimit(60n, caps, '50'), { limitType: 'daily', limit: '500', remaining: '50' });
  // an allowance not read yet: only the per-top-up cap is checked here
  assert.equal(overLimit(60n, caps, null), null);
  assert.equal(maxTopup('100', '400'), 100n);
  assert.equal(maxTopup('100', '50'), 50n);
  // the API's limitType wins over the inference from the cap
  assert.equal(limitKind({ limitType: 'daily', limit: '100' }, '100'), 'daily');
  const dialog = read('app/features/faucet/components/faucet-topup-dialog.vue');
  assert.match(dialog, /faucet\.topup\.leftToday/);
  assert.match(dialog, /@click="fillMax"/);
});

test('every select of the wallet and faucet dialogs has a linked label', () => {
  for (const file of [
    'wallet/components/wallet-deposit-dialog.vue',
    'wallet/components/wallet-transfer-dialog.vue',
    'wallet/components/wallet-withdraw-dialog.vue',
    'wallet/components/wallet-address-book.vue',
    'faucet/components/faucet-topup-dialog.vue',
  ]) {
    const source = read(`app/features/${file}`);
    const triggers = source.match(/<SelectTrigger\b[^>]*>/g) ?? [];
    assert.ok(triggers.length, file);
    for (const trigger of triggers) {
      const id = /\bid="([^"]+)"/.exec(trigger)?.[1];
      assert.ok(id, `${file}: ${trigger} has no id`);
      assert.ok(source.includes(`<Label for="${id}">`), `${file}: no label for ${id}`);
    }
  }
});

test('the withdrawal history shows loading and a failed read (ENG-100)', () => {
  const view = read('app/views/app/wallet/view.vue');
  assert.doesNotMatch(view, /<WalletWithdrawals\s+v-if=/);
  assert.match(view, /:failure="withdrawals\.loadFailure\.value"/);
  const card = read('app/features/wallet/components/wallet-withdrawals.vue');
  for (const part of ['<LoadError', '<Skeleton', '<InlineError']) assert.ok(card.includes(part), part);
});
