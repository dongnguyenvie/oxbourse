// Renders every email template to HTML and plain text with text/template placeholders for the
// Rust API (apps/rust-api/crates/infra/mailer/templates/gen). One file set per variant of the props that change
// the markup (locale, audience, ...); string props become `{{esc .key}}` in HTML and `{{.key}}` in
// text and subject. Run by `pnpm --filter @repo/email export:rust` after the package is built.
import { mkdir, rm, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderEmail } from '../dist/index.js';

// `--out <dir>` (relative to packages/email) writes the same files elsewhere: the Rust API
// (`export:rust`) renders them with a small placeholder substitution.
const here = dirname(fileURLToPath(import.meta.url));
const outArg = process.argv.indexOf('--out');
const OUT =
  outArg > 0
    ? join(here, '..', process.argv[outArg + 1])
    : join(here, '../../../apps/rust-api/crates/infra/mailer/templates/gen');
const LOCALES = ['en', 'vi'];

/**
 * strings: props sent by the caller as text; numbers: as numbers; dates: ISO props the caller sends
 * already formatted under another key; variants: props whose value changes the markup, in file-name
 * order. `omit` lists props left out for a variant value (marketing without a call to action).
 */
const TEMPLATES = {
  'otp-code': { strings: ['code'], numbers: ['expiresInMinutes'], variants: { locale: LOCALES } },
  'email-changed-notice': { variants: { locale: LOCALES } },
  'support-request-received': {
    strings: ['category', 'message', 'appVersion', 'platform', 'requestLocale', 'requesterEmail', 'adminUrl'],
    variants: { audience: ['inbox', 'member'], locale: LOCALES },
  },
  'support-request-reply': { strings: ['note', 'originalMessage'], variants: { locale: LOCALES } },
  'admin-invite': { strings: ['role', 'temporaryPassword', 'signInUrl'], variants: { locale: LOCALES } },
  'ledger-drift-alert': { strings: ['runId', 'adminUrl'], variants: { locale: LOCALES } },
  'wallet-alert': {
    strings: ['referenceId', 'adminUrl'],
    variants: { alert: ['deposit-reorged', 'hot-wallet-over-limit', 'chain-drift'], locale: LOCALES },
  },
  'data-export-ready': {
    strings: ['downloadUrl'],
    dates: {
      expiresAt: { sample: '2099-01-01T00:00:00.000Z', text: 'January 1, 2099', key: 'expiresAtText' },
    },
    variants: { locale: LOCALES },
  },
  'marketing-campaign': {
    strings: ['subject', 'preview', 'body', 'unsubscribeUrl'],
    cta: ['ctaLabel', 'ctaUrl'],
    variants: { locale: LOCALES, cta: ['1', '0'] },
  },
};

// Folder names of the API have no '-' (pnpm check:structure).
const dirName = (name) => name.replaceAll('-', '');
const sentinel = (key) => `HFPH${key}HFPH`;
const escapeRe = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function combos(variants) {
  let out = [{}];
  for (const [dim, values] of Object.entries(variants ?? {})) {
    out = out.flatMap((acc) => values.map((v) => ({ ...acc, [dim]: v })));
  }
  return out;
}

function placeholders(text, spec, html) {
  const wrap = (key) => (html ? `{{esc .${key}}}` : `{{.${key}}}`);
  let out = text;
  for (const key of [...(spec.strings ?? []), ...(spec.cta ?? [])]) {
    out = out.replace(new RegExp(sentinel(key), 'g'), wrap(key));
  }
  (spec.numbers ?? []).forEach((key, i) => {
    out = out.replace(new RegExp(String(900000001 + i), 'g'), wrap(key));
  });
  for (const d of Object.values(spec.dates ?? {})) {
    out = out.replace(new RegExp(escapeRe(d.text), 'g'), wrap(d.key));
  }
  return out;
}

await rm(OUT, { recursive: true, force: true });
await mkdir(OUT, { recursive: true });
await writeFile(join(OUT, '.keep'), '');

const manifest = {};
for (const [name, spec] of Object.entries(TEMPLATES)) {
  const keys = [...(spec.strings ?? []), ...(spec.cta ?? []), ...(spec.numbers ?? [])];
  for (const d of Object.values(spec.dates ?? {})) keys.push(d.key);
  manifest[name] = { dir: dirName(name), dims: Object.keys(spec.variants ?? {}), keys };
  const dir = dirName(name);
  await mkdir(join(OUT, dir), { recursive: true });
  for (const variant of combos(spec.variants)) {
    const props = {};
    for (const key of spec.strings ?? []) props[key] = sentinel(key);
    (spec.numbers ?? []).forEach((key, i) => (props[key] = 900000001 + i));
    for (const [key, d] of Object.entries(spec.dates ?? {})) props[key] = d.sample;
    for (const [dim, value] of Object.entries(variant)) {
      if (dim === 'cta') {
        if (value === '1') for (const key of spec.cta) props[key] = sentinel(key);
      } else {
        props[dim] = value;
      }
    }
    const { subject, html, text } = await renderEmail(name, props);
    const file = Object.values(variant).join('_') || 'default';
    await writeFile(join(OUT, dir, `${file}.html`), placeholders(html, spec, true));
    await writeFile(join(OUT, dir, `${file}.txt`), placeholders(text, spec, false));
    await writeFile(join(OUT, dir, `${file}_subject.txt`), placeholders(subject, spec, false));
  }
}
await writeFile(join(OUT, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`exported ${Object.keys(manifest).length} templates to ${OUT}`);
