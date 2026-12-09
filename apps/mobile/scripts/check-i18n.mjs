#!/usr/bin/env node
/**
 * Mobile i18n gate (ENG-113, ENG-493): the merged messages (`src/i18n/en.ts` and `vi.ts`: the app-shell
 * namespaces of `src/i18n/shell/` plus each feature's `src/features/<feature>/i18n/`) carry the same keys
 * with no empty value; every feature with an `i18n/` folder has both `en.ts` and `vi.ts` and is merged
 * under its folder name in camelCase; so do the native permission texts `src/i18n/native/en.json` and
 * `vi.json` (ENG-114); every literal key passed to `t()` / `i18n.t()` exists
 * (a plural key counts through its `_one` / `_other` forms, a template literal through the
 * prefix before its first `${}`, an `errorMessage(t, ns)` namespace by its prefix), and no `.tsx` under `app/` or `src/` carries bare UI text:
 * a JSX text node, or a static `placeholder` / `title` / `label` / `aria-label` /
 * `accessibilityLabel` with letters in it. Single characters and `shared/ui` are exempt.
 *
 * Usage: pnpm --filter mobile lint:i18n   (exits 1 on any finding)
 */
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const BARE_TEXT_EXEMPT = /^src\/shared\/ui\//;

// The message files import each other the way Metro does (`@/…`, no extension); resolve that here.
registerHooks({
  resolve(specifier, context, next) {
    const local = specifier.startsWith('@/') ? join(ROOT, 'src', specifier.slice(2)) : null;
    if (local) return next(pathToFileURL(`${local}.ts`).href, context);
    if (specifier.startsWith('.') && !/\.\w+$/.test(specifier)) return next(`${specifier}.ts`, context);
    return next(specifier, context);
  },
});
const { en } = await import('../src/i18n/en.ts');
const { vi } = await import('../src/i18n/vi.ts');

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
      if (name !== '__generated__' && name !== 'node_modules') sourceFiles(path, out);
    } else if (/\.tsx?$/.test(name) && !name.endsWith('.d.ts')) out.push(path);
  }
  return out;
}

const findings = [];

// ENG-493: one `i18n/` folder per feature, with both languages, merged under the folder's camelCase name.
const camel = (name) => name.replace(/-([a-z])/g, (_, c) => c.toUpperCase());
const merged = readFileSync(join(ROOT, 'src/i18n/en.ts'), 'utf8');
for (const feature of readdirSync(join(ROOT, 'src/features'))) {
  const dir = join(ROOT, 'src/features', feature, 'i18n');
  if (!existsSync(dir)) continue;
  for (const lang of ['en', 'vi'])
    if (!existsSync(join(dir, `${lang}.ts`)))
      findings.push(`src/features/${feature}/i18n/${lang}.ts is missing`);
  const extra = readdirSync(dir).filter((name) => !['en.ts', 'vi.ts'].includes(name));
  if (extra.length)
    findings.push(`src/features/${feature}/i18n/ holds ${extra.join(', ')}; only en.ts and vi.ts`);
  if (!merged.includes(`import { en as ${camel(feature)} } from '@/features/${feature}/i18n/en';`))
    findings.push(`src/i18n/en.ts does not merge src/features/${feature}/i18n as ${camel(feature)}`);
}

const enKeys = flatten(en);
const viKeys = flatten(vi);
for (const [key, value] of enKeys) {
  if (!viKeys.has(key)) findings.push(`vi is missing ${key}`);
  if (value === '') findings.push(`en has an empty value at ${key}`);
}
for (const [key, value] of viKeys) {
  if (!enKeys.has(key)) findings.push(`en is missing ${key}`);
  if (value === '') findings.push(`vi has an empty value at ${key}`);
}

// ENG-114: the OS permission texts, one JSON per language, keyed by the InfoPlist name.
const nativeEn = JSON.parse(readFileSync(join(ROOT, 'src/i18n/native/en.json'), 'utf8'));
const nativeVi = JSON.parse(readFileSync(join(ROOT, 'src/i18n/native/vi.json'), 'utf8'));
for (const [key, value] of Object.entries(nativeEn)) {
  if (!(key in nativeVi)) findings.push(`native/vi.json is missing ${key}`);
  if (!value) findings.push(`native/en.json has an empty value at ${key}`);
}
for (const [key, value] of Object.entries(nativeVi)) {
  if (!(key in nativeEn)) findings.push(`native/en.json is missing ${key}`);
  if (!value) findings.push(`native/vi.json has an empty value at ${key}`);
}

const leafOrBranch = (key) =>
  enKeys.has(key) ||
  enKeys.has(`${key}_one`) ||
  enKeys.has(`${key}_other`) ||
  [...enKeys.keys()].some((k) => k.startsWith(`${key}.`));
const prefixExists = (prefix) => [...enKeys.keys()].some((k) => k.startsWith(prefix));

const lineOf = (text, index) => text.slice(0, index).split('\n').length;

for (const file of [...sourceFiles(join(ROOT, 'app')), ...sourceFiles(join(ROOT, 'src'))]) {
  const rel = relative(ROOT, file);
  if (
    rel.startsWith('src/core/i18n/') ||
    rel.startsWith('src/i18n/') ||
    /^src\/features\/[^/]+\/i18n\//.test(rel)
  )
    continue;
  const text = readFileSync(file, 'utf8');
  for (const m of text.matchAll(/\bt\(\s*(['`])([^'`$]+)\1/g)) {
    if (!leafOrBranch(m[2])) findings.push(`${rel}:${lineOf(text, m.index)} unknown key '${m[2]}'`);
  }
  for (const m of text.matchAll(/\bt\(\s*`([^`$]+)\$\{/g)) {
    if (!prefixExists(m[1])) findings.push(`${rel}:${lineOf(text, m.index)} unknown key prefix '${m[1]}'`);
  }
  for (const m of text.matchAll(/\berrorMessage\(\s*t,\s*\[?\s*'([^']+)'/g)) {
    if (!prefixExists(`${m[1]}.`))
      findings.push(`${rel}:${lineOf(text, m.index)} unknown error namespace '${m[1]}'`);
  }
  if (!file.endsWith('.tsx') || BARE_TEXT_EXEMPT.test(rel)) continue;
  // A JSX text node: text between a tag's `>` (not an arrow's `=>`) and the next `<` or `{`.
  for (const m of text.matchAll(/(?<![=-])>([^<>{}]*)(?=[<{])/g)) {
    const node = m[1].trim();
    if (node.length > 1 && /\p{L}/u.test(node) && !/[;=()]|&&|\|\||^,/.test(node))
      findings.push(`${rel}:${lineOf(text, m.index)} bare text "${node.slice(0, 40)}"`);
  }
  for (const m of text.matchAll(/\s(placeholder|title|label|aria-label|accessibilityLabel)="([^"]*)"/g)) {
    if (m[2].length > 1 && /\p{L}/u.test(m[2]))
      findings.push(`${rel}:${lineOf(text, m.index)} bare ${m[1]} "${m[2].slice(0, 40)}"`);
  }
}

if (findings.length) {
  console.error(findings.join('\n'));
  console.error(`\n${findings.length} i18n finding(s).`);
  process.exit(1);
}
console.log(
  `i18n ok: ${enKeys.size} keys and ${Object.keys(nativeEn).length} native permission texts, EN / VI in parity.`,
);
