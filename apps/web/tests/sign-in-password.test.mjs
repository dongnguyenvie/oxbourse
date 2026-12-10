// WEB-75, WEB-76, ACC-196..ACC-205 (OXB-15.45): the email + password sign-in form, the code flow
// behind the server's switch, and the password settings. Plain `node --test`: Node strips the
// types, so only modules with no `~` import are loaded; wiring is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const messages = (lang) => JSON.parse(read(`i18n/locales/${lang}.json`));

test('a new password is 8 to 128 characters, counted as the API counts them (ACC-198)', async () => {
  const { passwordFits } = await import('../app/features/auth/password-rules.ts');
  assert.equal(passwordFits('1234567'), false);
  assert.equal(passwordFits('12345678'), true);
  // eight characters of four bytes each still fit
  assert.equal(passwordFits('😀😀😀😀😀😀😀😀'), true);
  assert.equal(passwordFits('😀'.repeat(7)), false);
  assert.equal(passwordFits('x'.repeat(128)), true);
  assert.equal(passwordFits('x'.repeat(129)), false);
});

test('the email is trimmed and lower-cased before it is sent (ACC-1)', async () => {
  const { normalizeEmail, EMAIL_PATTERN } = await import('../app/features/auth/password-rules.ts');
  assert.equal(normalizeEmail('  A@X.io '), 'a@x.io');
  assert.ok(EMAIL_PATTERN.test('a@x.io'));
  assert.ok(!EMAIL_PATTERN.test('nope'));
});

test('the form signs in or signs up through the session route (ACC-199, ACC-200)', () => {
  const form = read('app/features/auth/components/password-step.vue');
  assert.match(form, /run\(mode\.value === 'signUp' \? 'passwordSignUp' : 'password'/);
  assert.match(form, /autocomplete="mode === 'signUp' \? 'new-password' : 'current-password'"/);
  assert.match(form, /passwordFits\(password\.value\)/);
  assert.match(form, /ErrorCode\.WEAK_PASSWORD/);
  const route = read('server/api/session/sign-in.post.ts');
  assert.match(route, /password: signInWithPassword/);
  assert.match(route, /passwordSignUp: signUpWithPassword/);
  assert.match(read('app/core/session/session-types.ts'), /'password', 'passwordSignUp'/);
});

test('the code flow shows only when the server has it on (ACC-197, WEB-75)', () => {
  const view = read('app/views/sign-in/index/view.vue');
  assert.match(view, /useAuthMethods\(\)/);
  assert.match(view, /methods\.emailCode\.value && \(codeChosen\.value \|\| !methods\.password\.value\)/);
  assert.match(view, /<AuthPasswordStep v-if="showPassword"/);
  assert.match(view, /<AuthEmailStep v-else-if="showCode"/);
  // the methods are read from the public operation; a failure keeps the password form
  const methods = read('app/features/auth/composables/use-auth-methods.ts');
  assert.match(methods, /await authMethods\(\)/);
  assert.match(methods, /password: true, emailCode: false/);
});

test('the step-up asks for the password when codes are off (SEC-9, ACC-202)', () => {
  const dialog = read('app/features/auth/components/step-up-dialog.vue');
  assert.match(dialog, /byPassword = computed\(\(\) => !methods\.emailCode\.value\)/);
  assert.match(dialog, /if \(!byPassword\.value\) void sendCode\(\)/);
  assert.match(
    read('app/features/auth/composables/use-step-up.ts'),
    /verifyStepUpPassword\(\{ password \}\)/,
  );
});

test('settings set or change the password; the email change needs codes (WEB-76)', () => {
  const settings = read('app/features/settings/composables/use-password-settings.ts');
  assert.match(settings, /withStepUp\(\(\) => setPassword\(\{ password \}\)\)/);
  assert.match(settings, /changePassword\(\{ currentPassword, newPassword \}\)/);
  const column = read('app/views/app/settings/index/account-column.vue');
  assert.match(column, /<Button\s+v-if="emailCode"/);
  assert.match(column, /emit\('editPassword'\)/);
});

test('every password refusal has copy in both languages (ENG-96)', () => {
  for (const lang of ['en', 'vi']) {
    const m = messages(lang);
    for (const code of ['INVALID_CREDENTIALS', 'EMAIL_IN_USE', 'WEAK_PASSWORD', 'AUTH_METHOD_DISABLED'])
      assert.ok(m.auth.errors[code], `${lang} auth ${code}`);
    for (const code of ['INVALID_CREDENTIALS', 'WEAK_PASSWORD', 'PASSWORD_ALREADY_SET', 'PASSWORD_NOT_SET'])
      assert.ok(m.settings.errors[code], `${lang} settings ${code}`);
  }
});
