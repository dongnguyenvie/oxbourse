#!/usr/bin/env node
/**
 * Web i18n gate (ENG-84, ENG-87, ENG-88): `apps/web/i18n/locales/en.json` and `vi.json`
 * carry the same keys, every literal key the code passes to `t()` / `$t()` /
 * `te()` / `tm()` exists, no locale key is left unreferenced, and no `.vue`
 * template outside `shared/ui` and the dev-only design system carries bare
 * text (a text node or a static `alt` / `placeholder` / `title` / `aria-label` /
 * `label` with letters in it). Single-character brand glyphs and HTML entities
 * are allowed. Every message also compiles with vue-i18n's message compiler: a
 * bare `@` (linked message), an unbalanced `{` / `}` or a broken placeholder fails
 * here instead of taking the whole app down at runtime (escape with `{'@'}`).
 *
 * "Referenced" is generous on purpose, because keys are often built at runtime:
 * a locale key counts as used when any string literal in the web app equals it
 * or one of its parent paths (`'admin.errors'`), or when a template literal or a
 * `'prefix.' + x` concatenation starts with one of its parents
 * (`` `lookingFor.${value}` `` covers every `lookingFor.*` key). A key that only
 * a dynamic segment in the middle reaches (`` `a.${x}.title` ``) is covered by
 * its `a.` prefix. So the unreferenced list is a floor, not a proof of use.
 *
 * Usage: node scripts/check-web-i18n.mjs   (exits 1 on any finding)
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const WEB = join(REPO_ROOT, 'apps/web');
const LOCALES = join(WEB, 'i18n/locales');
const SKIP_DIRS = new Set(['node_modules', '.nuxt', '.output', '__generated__', 'i18n', 'public']);
/** Bare-string scan only: shadcn primitives and the dev-only `/design-system` showcase (fixture copy). */
const BARE_TEXT_EXEMPT = /(^|\/)(shared\/ui|views\/design-system)\/|(^|\/)pages\/design-system\.vue$/;

/** vue-i18n's own compiler, reached through the web app's dependency chain (no extra dependency). */
function messageCompiler() {
  let require = createRequire(join(WEB, 'package.json'));
  for (const dep of ['@nuxtjs/i18n', 'vue-i18n', '@intlify/core-base'])
    require = createRequire(require.resolve(`${dep}/package.json`));
  return require('@intlify/message-compiler');
}

function flatten(obj, prefix = '', out = new Map()) {
  for (const [key, value] of Object.entries(obj)) {
    const path = prefix ? `${prefix}.${key}` : key;
    if (value && typeof value === 'object') flatten(value, path, out);
    else out.set(path, value);
  }
  return out;
}

function sourceFiles(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (!SKIP_DIRS.has(name)) sourceFiles(path, out);
    } else if (/\.(vue|ts)$/.test(name)) out.push(path);
  }
  return out;
}

const en = flatten(JSON.parse(readFileSync(join(LOCALES, 'en.json'), 'utf8')));
const vi = flatten(JSON.parse(readFileSync(join(LOCALES, 'vi.json'), 'utf8')));
const problems = [];

for (const key of en.keys()) if (!vi.has(key)) problems.push(`missing in vi.json: ${key}`);
for (const key of vi.keys()) if (!en.has(key)) problems.push(`missing in en.json: ${key}`);
const { baseCompile } = messageCompiler();
for (const [locale, messages] of [
  ['en', en],
  ['vi', vi],
]) {
  for (const [key, value] of messages) {
    if (typeof value !== 'string') continue;
    const errors = [];
    baseCompile(value, { onError: (error) => errors.push(error.message) });
    if (!errors.length) continue;
    // `@handle`, `a@b.com`: the usual cause, named so the fix is obvious.
    const hint = /@/.test(value.replace(/\{[^}]*\}/g, '')) ? `; a literal @ is written {'@'}` : '';
    problems.push(`does not compile in ${locale}.json (${errors[0]}${hint}): ${key}`);
  }
}
for (const [key, value] of [...en, ...vi]) {
  if (/_(zero|one|two|few|many|other)$/.test(key))
    problems.push(`i18next plural suffix (use a | pipe plural): ${key}`);
  if (value === '') problems.push(`empty value: ${key}`);
}

const KEY = String.raw`[A-Za-z][\w-]*(?:\.[\w-]+)*`;
const literals = new Set();
const prefixes = new Set();
const called = [];

for (const file of sourceFiles(WEB)) {
  const source = readFileSync(file, 'utf8');
  for (const m of source.matchAll(new RegExp(String.raw`(['"\`])(${KEY})\1`, 'g'))) literals.add(m[2]);
  for (const m of source.matchAll(new RegExp(String.raw`\`(${KEY})\.\$\{`, 'g'))) prefixes.add(m[1]);
  for (const m of source.matchAll(new RegExp(String.raw`(['"\`])(${KEY})\.\1\s*\+`, 'g'))) prefixes.add(m[2]);
  for (const m of source.matchAll(new RegExp(String.raw`\b\$?(?:t|te|tm)\(\s*(['"])(${KEY})\1`, 'g'))) {
    called.push([relative(REPO_ROOT, file), m[2]]);
  }
  if (file.endsWith('.vue') && !BARE_TEXT_EXEMPT.test(relative(WEB, file).split(sep).join('/')))
    problems.push(...bareText(file, source));
}

function bareText(file, source) {
  const template = source.match(/<template>([\s\S]*)<\/template>/)?.[1];
  if (!template) return [];
  const markup = template.replace(/<!--[\s\S]*?-->/g, '');
  const found = [];
  for (const m of markup.matchAll(/\s(alt|placeholder|title|aria-label|label)="([^"]*[A-Za-z][^"]*)"/g))
    found.push(m[0].trim());
  const text = markup.replace(/<(?:[^>"']|"[^"]*"|'[^']*')*>/g, '\0').replace(/\{\{[\s\S]*?\}\}/g, '');
  for (const node of text.split('\0').map((s) => s.trim())) {
    if (/[A-Za-z]/.test(node) && node.length > 1 && !/^&\w+;$/.test(node)) found.push(node.slice(0, 60));
  }
  return found.map((text) => `bare text in ${relative(REPO_ROOT, file)}: ${text}`);
}

const parents = (key) => key.split('.').map((_, i, parts) => parts.slice(0, i + 1).join('.'));
const isTree = (key) => en.has(key) || [...en.keys()].some((k) => k.startsWith(`${key}.`));

for (const [file, key] of called) if (!isTree(key)) problems.push(`unknown key in ${file}: ${key}`);
for (const key of en.keys()) {
  const chain = parents(key);
  if (!chain.some((p) => literals.has(p) || prefixes.has(p))) problems.push(`unreferenced: ${key}`);
}

if (problems.length) {
  console.error(problems.join('\n'));
  console.error(`\n${problems.length} i18n problem(s); ${en.size} keys in en.json.`);
  process.exit(1);
}
console.log(`i18n ok: ${en.size} keys, en/vi in parity, all referenced.`);
