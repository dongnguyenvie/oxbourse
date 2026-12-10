// `pnpm check:docs` and what it guards (ENG-536, ENG-583, MKD-1).
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { agentDocs, missingPaths } from './doc-paths.mjs';

const root = resolve(fileURLToPath(import.meta.url), '../..');
const read = (path) => readFileSync(join(root, path), 'utf8');

test('a missing path is reported; existing, pattern and declared-absent ones are not', () => {
  const dir = mkdtempSync(join(tmpdir(), 'check-docs-'));
  try {
    mkdirSync(join(dir, 'docs'));
    writeFileSync(join(dir, 'docs/real.md'), 'x\n');
    writeFileSync(
      join(dir, 'docs/a.md'),
      [
        '<!-- check:docs absent: apps/mobile -->',
        '`docs/real.md` `docs/real.md:1` `docs/<name>.md` `apps/mobile/src` [r](./real.md)',
        '`apps/gone/CLAUDE.md`',
        '[gone](./gone.md)',
      ].join('\n'),
    );
    assert.deepEqual(
      missingPaths(dir, [join(dir, 'docs/a.md')]).map((m) => [m.line, m.path]),
      [
        [3, 'apps/gone/CLAUDE.md'],
        [4, './gone.md'],
      ],
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('every path the agent docs name exists', () => {
  assert.deepEqual(
    missingPaths(root, agentDocs(root)).map((m) => `${relative(root, m.file)}:${m.line} ${m.path}`),
    [],
  );
});

test('the architecture doc names only tools, kernel crates and adapter paths that exist', () => {
  const doc = read('docs/rust-api-architecture.md');
  const tools = readdirSync(join(root, 'apps/rust-api/tools'));
  for (const [name] of doc.matchAll(/\bcheck_[a-z_]+/g)) {
    assert.ok(tools.includes(name) || name === 'check_tables', `no tool ${name}`);
  }
  for (const crate of readdirSync(join(root, 'apps/rust-api/crates/kernel'))) {
    assert.match(doc, new RegExp(`oxb_kernel_${crate}\\b`));
  }
  assert.match(doc, /engines\/<e>/);
  assert.match(doc, /adapters\/<consumer>_<provider>\.rs/);
});

test('an adapter file starts <consumer>_<provider> for the adapters named by OXB-15.30', () => {
  const files = readdirSync(join(root, 'apps/rust-api/crates/app/src/adapters'));
  for (const old of [
    'copytrading_mirror',
    'copytrading_desk',
    'copytrading_stats',
    'paper_stakes',
    'futures_risk_book',
  ]) {
    assert.ok(!files.includes(`${old}.rs`), `${old}.rs`);
  }
});

// The names come from the *Feed adapters* table, so this file repeats none (MKD-1).
test('no task file names a price source', () => {
  const table = read('apps/specs/specs/oxbourse/market-data.md');
  const names = [...table.matchAll(/^\| ([a-z]+) \| (?:built|not chosen) \|/gm)]
    .map((m) => m[1])
    // One source's name is an everyday word of these files.
    .filter((name) => name !== 'gate');
  assert.ok(names.length > 5);
  const pattern = new RegExp(
    `(?<![a-z])(${names.join('|')}|crypto\\.com|huobi)(?![a-z])|(?<![A-Za-z])Gate public|\\bgate(\\.rs|_trades)`,
    'i',
  );
  const tasks = join(root, 'apps/specs/specs/tasks');
  const found = readdirSync(tasks, { recursive: true })
    .filter((file) => file.endsWith('.md'))
    .flatMap((file) =>
      [file, ...readFileSync(join(tasks, file), 'utf8').split('\n')]
        .filter((line) => pattern.test(line))
        .map((line) => `${file}: ${line.slice(0, 80)}`),
    );
  assert.deepEqual(found, []);
});
