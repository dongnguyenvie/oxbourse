#!/usr/bin/env node
/**
 * Web error-handling gate (ENG-307: ENG-300, ENG-101). Over every `.ts` / `.vue` file in `apps/web`
 * (generated code and locales aside):
 *
 * 1. No error code is written as a string. A quoted value that is a key of `ErrorCode`
 *    (`packages/core`), `WebErrorCode` or `HttpErrorCode` (`app/core/api/api-errors.ts`)
 *    is reported anywhere outside those definitions: compare and build with `ErrorCode.X`.
 * 2. No silently swallowed error. A `catch` block either uses the error it binds, rethrows,
 *    calls `reportError` / `ignoreError`, or says in a `//` comment why the failure is expected.
 *    A `.catch(...)` handler is `ignoreError('<reason>')`, `reportError`, or a function that
 *    uses the error it receives.
 *
 * Usage: node scripts/check-web-errors.mjs   (exits 1 on any finding)
 */
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const WEB = join(REPO_ROOT, 'apps/web');
const SKIP_DIRS = new Set([
  'node_modules',
  '.nuxt',
  '.output',
  '.data',
  '.nitro',
  '.cache',
  'dist',
  'public',
  'i18n',
  '__generated__',
]);
const SOURCE = /\.(ts|vue)$/;
const WEB_CODES_FILE = 'app/core/api/api-errors.ts';

function* walk(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (!SKIP_DIRS.has(entry.name)) yield* walk(join(dir, entry.name));
    } else if (SOURCE.test(entry.name)) yield join(dir, entry.name);
  }
}

const keysOf = (text) => new Set([...text.matchAll(/^\s+([A-Z][A-Z0-9_]*): '\1',$/gm)].map((m) => m[1]));
const codes = new Set([
  ...keysOf(readFileSync(join(REPO_ROOT, 'packages/core/src/constants/error-code.constant.ts'), 'utf8')),
  ...keysOf(readFileSync(join(WEB, WEB_CODES_FILE), 'utf8')),
]);

/** The text from `open` (an index of `{`) to its matching `}`; strings and comments are not parsed. */
function block(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}' && --depth === 0) return text.slice(open + 1, i);
  }
  return text.slice(open + 1);
}

/** The argument of `.catch(` starting at `open` (the index of `(`), up to its matching `)`. */
function args(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')' && --depth === 0) return text.slice(open + 1, i);
  }
  return text.slice(open + 1);
}

const uses = (body, name) => !!name && new RegExp(`\\b${name}\\b`).test(body);
const handled = (body) => /\b(reportError|ignoreError)\b|\bthrow\b|\/\//.test(body);

const findings = [];
for (const file of walk(WEB)) {
  const rel = relative(WEB, file).split(sep).join('/');
  const text = readFileSync(file, 'utf8');
  const lineOf = (index) => text.slice(0, index).split('\n').length;

  if (rel !== WEB_CODES_FILE) {
    for (const match of text.matchAll(/(['"])([A-Z][A-Z0-9_]*)\1/g)) {
      if (codes.has(match[2]))
        findings.push(`${rel}:${lineOf(match.index)}  code '${match[2]}' as a string (ENG-300)`);
    }
  }

  for (const match of text.matchAll(/\bcatch\s*(?:\(\s*([A-Za-z_$][\w$]*)[^)]*\))?\s*\{/g)) {
    const body = block(text, match.index + match[0].length - 1);
    if (!uses(body, match[1]) && !handled(body))
      findings.push(`${rel}:${lineOf(match.index)}  catch swallows the error (ENG-101)`);
  }
  for (const match of text.matchAll(/\.catch\(/g)) {
    const handler = args(text, match.index + match[0].length - 1).trim();
    if (/^(ignoreError|reportError)\b/.test(handler)) continue;
    const param = handler.match(/^(?:async\s*)?\(?\s*([A-Za-z_$][\w$]*)/)?.[1];
    const body = handler.replace(/^[^=]*=>/, '');
    if (!(param && !param.startsWith('_') && uses(body, param)) && !handled(body)) {
      findings.push(`${rel}:${lineOf(match.index)}  .catch() swallows the error (ENG-101)`);
    }
  }
}

if (findings.length) {
  console.error(
    `check-web-errors: ${findings.length} finding(s)\n${findings.map((f) => `  ${f}`).join('\n')}`,
  );
  process.exit(1);
}
console.log(`check-web-errors: ok (${codes.size} codes)`);
