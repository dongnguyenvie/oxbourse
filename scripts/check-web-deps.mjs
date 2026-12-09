#!/usr/bin/env node
/**
 * Web dependency gate (ENG-262): every entry in `apps/web/package.json`
 * `dependencies` / `devDependencies` is used. A package counts as used when a
 * file in `apps/web` names it in a string (`import … from 'x'`, `import('x/y')`,
 * a CSS `@import 'x'`, a `modules: ['x']` entry, a tsconfig `extends`), when a
 * package script runs it, or, for `@types/x`, when `x` is itself used.
 * `TOOLS` lists the few that are used only by convention.
 *
 * Usage: node scripts/check-web-deps.mjs   (exits 1 on any unused package)
 */
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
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
  'locales',
]);
const SOURCE = /\.(ts|vue|js|mjs|css|json)$/;
/** Used without being named in a file: the `vue-tsc` behind `nuxt typecheck`. */
const TOOLS = new Set(['vue-tsc', 'typescript']);

function* walk(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (!SKIP_DIRS.has(entry.name)) yield* walk(join(dir, entry.name));
    } else yield join(dir, entry.name);
  }
}

const pkg = JSON.parse(readFileSync(join(WEB, 'package.json'), 'utf8'));
const deps = [...Object.keys(pkg.dependencies ?? {}), ...Object.keys(pkg.devDependencies ?? {})];
const scripts = Object.values(pkg.scripts ?? {}).join('\n');
const sources = [];
for (const file of walk(WEB)) {
  if (SOURCE.test(file) && relative(WEB, file) !== 'package.json') sources.push(readFileSync(file, 'utf8'));
}
const text = sources.join('\n');
const escape = (s) => s.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
const named = (name) => new RegExp(`['"]${escape(name)}(/[^'"]*)?['"]`).test(text);
const binName = (name) => name.split('/').pop();
const used = (name) =>
  TOOLS.has(name) ||
  named(name) ||
  new RegExp(`(^|[\\s&|;])${escape(binName(name))}(\\s|$)`, 'm').test(scripts) ||
  (name.startsWith('@types/') && (name === '@types/node' || used(name.slice('@types/'.length))));

const unused = deps.filter((name) => !used(name));
if (unused.length) {
  console.error(
    `check-web-deps: ${unused.length} unused package(s) in apps/web/package.json (ENG-262)\n${unused.map((n) => `  ${n}`).join('\n')}`,
  );
  process.exit(1);
}
console.log(`check-web-deps: ok (${deps.length} packages)`);
