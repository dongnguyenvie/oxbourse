// SEC-9, XUI-6, XUI-24: the wallet's step-up follows the server's auth methods. With email codes
// off (AUTH_EMAIL_CODE_ENABLED=false) the address book and the withdraw dialog ask for the
// password (`verifyStepUpPassword`) and say so; with codes on they email a code. Plain
// `node --test`: the wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const messages = (lang) => JSON.parse(read(`i18n/locales/${lang}.json`));
const wallet = (file) => read(`app/features/wallet/${file}`);

test('the address book text names the step-up the deployment uses, in both languages', () => {
  const book = wallet('components/wallet-address-book.vue');
  assert.match(book, /byPassword = computed\(\(\) => !methods\.emailCode\.value\)/);
  assert.match(
    book,
    /byPassword \? 'wallet\.addresses\.descriptionPassword' : 'wallet\.addresses\.description'/,
  );
  for (const lang of ['en', 'vi']) {
    const { addresses, stepUp } = messages(lang).wallet;
    assert.ok(addresses.descriptionPassword, `${lang} descriptionPassword`);
    assert.ok(stepUp.passwordLabel && stepUp.passwordPrompt, `${lang} stepUp`);
  }
  const en = messages('en').wallet.addresses;
  assert.match(en.description, /email code/);
  assert.match(en.descriptionPassword, /password/);
  assert.doesNotMatch(en.descriptionPassword, /email code/);
});

test('with codes off no code is emailed and the password opens the window', () => {
  for (const file of ['components/wallet-address-book.vue', 'components/wallet-withdraw-dialog.vue']) {
    const source = wallet(file);
    assert.match(source, /byPassword\.value \|\| \(await stepUp\.request\(/, file);
    assert.match(
      source,
      /byPassword\.value \? await stepUp\.verifyPassword\(secret\) : await stepUp\.verify\(secret\)/,
      file,
    );
    assert.match(source, /:by-password="byPassword"/, file);
  }
  assert.match(wallet('composables/use-step-up.ts'), /verifyStepUpPassword\(\{ password \}\)/);
  const step = wallet('components/wallet-step-up-code.vue');
  assert.match(step, /v-if="byPassword"[\s\S]*type="password"/);
  assert.match(step, /if \(props\.byPassword\)/);
});
