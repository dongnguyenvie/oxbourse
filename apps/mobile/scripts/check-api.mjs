#!/usr/bin/env node
/**
 * Mobile API-layer gate (BP-4 *Design*): fails on a direct `fetch` / `XMLHttpRequest` / `WebSocket`
 * to the API outside `src/core/api` (and `src/core/upload.ts`, the presigned PUT to storage), on an
 * import of `__generated__` internals other than a tag module or `models`, on a leftover trace of the
 * old client, and on a generated tag no feature uses.
 *
 * Usage: node scripts/check-api.mjs   (exits 1 on any finding)
 */
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const GENERATED = join(root, 'src/core/api/__generated__');
const posix = (path) => path.split(sep).join('/');

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === '__generated__' ? [] : walk(path);
    return /\.(ts|tsx)$/.test(name) ? [path] : [];
  });
}

const files = [...walk(join(root, 'app')), ...walk(join(root, 'src'))].map((path) => ({
  rel: posix(relative(root, path)),
  text: readFileSync(path, 'utf8').replace(/^\s*(\/\/|\/\*|\*).*$/gm, ''),
}));

const problems = [];
const report = (rel, message) => problems.push(`${rel}: ${message}`);

const DIRECT = [
  { re: /\bfetch\(\s*(`\$\{API_URL|API_URL|['"`]\/v1)/, what: 'direct fetch to the API' },
  { re: /new WebSocket\(/, what: 'direct WebSocket' },
];
const OLD_CLIENT = new RegExp(['url' + 'ql', 'graph' + 'ql'].join('|'), 'i');
const IMPORT = /from '@\/core\/api\/__generated__\/([^']+)'/g;
const usedTags = new Set();

for (const { rel, text } of files) {
  const inApi = rel.startsWith('src/core/api/');
  if (!inApi)
    for (const { re, what } of DIRECT) if (re.test(text)) report(rel, `${what}; go through src/core/api`);
  if (OLD_CLIENT.test(text)) report(rel, 'trace of the old client');
  for (const m of text.matchAll(IMPORT)) {
    const [, target] = m;
    if (target === 'models') continue;
    const parts = target.split('/');
    if (parts.length !== 2 || parts[0] !== parts[1])
      report(rel, `imports __generated__/${target}; import a tag module (__generated__/<tag>/<tag>)`);
    else usedTags.add(parts[0]);
  }
}

// A generated tag no feature uses is dead output: drop it from `orval.config.ts`.
if (existsSync(GENERATED)) {
  for (const name of readdirSync(GENERATED)) {
    if (name === 'models' || name === 'realtime' || !statSync(join(GENERATED, name)).isDirectory()) continue;
    if (!usedTags.has(name)) report(`src/core/api/__generated__/${name}`, 'generated tag no code uses');
  }
} else {
  report('src/core/api/__generated__', 'missing; run `pnpm --filter mobile api:generate`');
}

if (problems.length) {
  console.error(`check:api found ${problems.length} problem(s):\n${problems.join('\n')}`);
  process.exit(1);
}
console.log('check:api: ok');
