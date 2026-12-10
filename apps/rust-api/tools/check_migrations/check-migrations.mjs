#!/usr/bin/env node
// check:migrations (ENG-400, ENG-550) on apps/rust-api/migrations, the sqlx migrations
// (it was a port of the removed Go tools/checkmigrations):
//
//   - every file is <YYYYMMDDHHMMSS>_<module>_<what>.sql (a real UTC time, lowercase words joined
//     by `_`), the baseline is <timestamp>_baseline.sql and sorts first; no folder, no sqlx
//     `.up.sql` / `.down.sql` pair and no leftover goose marker from the removed Go API (migrations run forward only);
//   - no two files share a timestamp (the sqlx version);
//   - a migration already on origin/master is not edited, renamed or deleted (git diff against
//     origin/master; skipped with a warning when git or the remote ref is unavailable).
import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ownerOf } from '../table-owners.mjs';

const NAME = 'check:migrations';
const BASE_REF = 'origin/master';
const MIGRATIONS = 'apps/rust-api/migrations';
const FILE = /^(\d{14})_([a-z0-9]+(?:_[a-z0-9]+)*)\.sql$/;

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../../..');
const dir = join(root, MIGRATIONS);
const problems = [];
const fail = (msg) => problems.push(msg);
const warn = (msg) => console.error(`${NAME}: warning: ${msg}`);

/** A real date and time in UTC: the 14 digits round-trip through Date. */
function realStamp(s) {
  const [y, mo, d, h, mi, se] = [s.slice(0, 4), ...s.slice(4).match(/../g)].map(Number);
  const t = new Date(Date.UTC(y, mo - 1, d, h, mi, se));
  return (
    t.getUTCFullYear() === y &&
    t.getUTCMonth() === mo - 1 &&
    t.getUTCDate() === d &&
    t.getUTCHours() === h &&
    t.getUTCMinutes() === mi &&
    t.getUTCSeconds() === se
  );
}

let entries;
try {
  entries = readdirSync(dir);
} catch (e) {
  console.error(`${NAME}: ${e.message}`);
  process.exit(1);
}

const byStamp = new Map();
const names = [];
for (const e of entries) {
  if (e === '.gitkeep') continue;
  if (statSync(join(dir, e)).isDirectory()) {
    fail(`${e}: a folder, migrations are .sql files`);
    continue;
  }
  const m = e.match(FILE);
  if (!m || /\.(up|down)\.sql$/.test(e)) {
    fail(`${e}: name is not <YYYYMMDDHHMMSS>_<module>_<what>.sql in lowercase snake_case`);
    continue;
  }
  if (!realStamp(m[1])) fail(`${e}: ${m[1]} is not a date and time`);
  if (!m[2].includes('_') && m[2] !== 'baseline')
    fail(`${e}: name needs <module>_<what> (only the baseline is a single word)`);
  if (/^--\s*\+goose\b/m.test(readFileSync(join(dir, e), 'utf8')))
    fail(`${e}: a goose marker; sqlx runs the whole file forward (no Up / Down sections)`);
  byStamp.set(m[1], [...(byStamp.get(m[1]) ?? []), e]);
  names.push(e);
}
for (const [stamp, fs] of byStamp) {
  if (fs.length > 1) fail(`timestamp ${stamp} is used by ${fs.join(', ')}`);
}
names.sort();
const baselines = names.filter((n) => n.endsWith('_baseline.sql'));
if (baselines.length !== 1) fail(`expected one <timestamp>_baseline.sql, found ${baselines.length}`);
else if (names[0] !== baselines[0])
  fail(`${names[0]} sorts before ${baselines[0]}: the baseline comes first`);

checkPublished();

checkForeignKeys();

/**
 * ENG-129, ENG-593: a foreign key joins one module's tables. The exceptions are the auth sign-in rows
 * (`identities`, `sessions`, `consents`), which cascade from `users`. The key set is the one the
 * files leave: a later `DROP CONSTRAINT`, `DROP COLUMN` or `DROP TABLE` removes it.
 */
function checkForeignKeys() {
  const SCHEMA_TABLE = String.raw`(?:"?(\w+)"?\.)?"?(\w+)"?`;
  const create = new RegExp(
    String.raw`CREATE TABLE (?:IF NOT EXISTS )?${SCHEMA_TABLE}\s*\(([\s\S]*?)\n\);`,
    'gi',
  );
  const alterFk = new RegExp(
    String.raw`ALTER TABLE (?:ONLY )?${SCHEMA_TABLE}\s+ADD CONSTRAINT "?(\w+)"?\s+FOREIGN KEY[^;]*?REFERENCES\s+${SCHEMA_TABLE}`,
    'gi',
  );
  const bodyFk = new RegExp(
    String.raw`(?:CONSTRAINT "?(\w+)"?\s+)?(?:FOREIGN KEY[^,]*?)?REFERENCES\s+${SCHEMA_TABLE}`,
    'gi',
  );
  const dropConstraint = new RegExp(
    String.raw`ALTER TABLE (?:ONLY )?${SCHEMA_TABLE}\s+DROP CONSTRAINT (?:IF EXISTS )?"?(\w+)"?`,
    'gi',
  );
  const dropTable = new RegExp(String.raw`DROP TABLE (?:IF EXISTS )?${SCHEMA_TABLE}`, 'gi');
  const keys = new Map(); // `<table>.<constraint>` -> { table, target, file }
  for (const name of names) {
    const sql = readFileSync(join(dir, name), 'utf8');
    for (const [, schema, table, body] of sql.matchAll(create)) {
      if (schema && schema !== 'public') continue;
      for (const [, cname, tschema, target] of body.matchAll(bodyFk)) {
        if (tschema && tschema !== 'public') continue;
        keys.set(`${table}.${cname ?? `~${keys.size}`}`, { table, target, file: name });
      }
    }
    for (const [, schema, table, cname, tschema, target] of sql.matchAll(alterFk)) {
      if ((schema && schema !== 'public') || (tschema && tschema !== 'public')) continue;
      keys.set(`${table}.${cname}`, { table, target, file: name });
    }
    for (const [, , table, cname] of sql.matchAll(dropConstraint)) keys.delete(`${table}.${cname}`);
    for (const [, , table] of sql.matchAll(dropTable))
      for (const [k, v] of keys) if (v.table === table) keys.delete(k);
  }
  for (const [key, { table, target, file }] of keys) {
    const from = ownerOf(table);
    const to = ownerOf(target);
    if (!from || !to || from === to) continue;
    if (from === 'auth' && target === 'users') continue;
    fail(
      `${file}: ${key} references ${target} (${to}), a table of another module than ${table} (${from}); ` +
        `use a bare uuid column and drop the key (ENG-129, ENG-593)`,
    );
  }
}

if (problems.length) {
  for (const p of problems) console.error(`${NAME}: ${p}`);
  console.error(`${NAME}: ${problems.length} problem(s)`);
  process.exit(1);
}
console.log(`${NAME}: ${names.length} migration(s), unique timestamps, baseline first`);

function git(...args) {
  return spawnSync('git', ['-C', root, ...args], { encoding: 'utf8' });
}

/** Fails on a change to a migration file that already exists on origin/master. */
function checkPublished() {
  if (git('rev-parse', '--verify', '--quiet', BASE_REF).status !== 0) {
    warn(`${BASE_REF} not found: skipped the check for edited published migrations`);
    return;
  }
  const committed = git('diff', '--name-status', '--no-renames', `${BASE_REF}...HEAD`, '--', MIGRATIONS);
  if (committed.status !== 0) {
    warn(`git diff failed (${committed.stderr.trim()}): skipped the check for edited published migrations`);
    return;
  }
  // The one-time fold (docs/new-project.md §3.7): a fork with no deployed database replaces the
  // published baseline and the migrations after it with one new baseline (a new timestamp), so
  // every published file goes. Once a baseline is published, only the checks above apply.
  const published = git('ls-tree', '--name-only', `${BASE_REF}:${MIGRATIONS}/`).stdout.split('\n');
  const publishedBaseline = published.find((n) => n.endsWith('_baseline.sql'));
  if (publishedBaseline && !names.includes(publishedBaseline) && baselines.length === 1) return;
  // The working tree too: an edit not committed yet.
  const dirty = git('diff', '--name-status', '--no-renames', 'HEAD', '--', MIGRATIONS);
  for (const line of `${committed.stdout}\n${dirty.stdout ?? ''}`.split('\n')) {
    const [status, path] = line.trim().split('\t');
    if (!path || status === 'A') continue;
    if (git('cat-file', '-e', `${BASE_REF}:${path}`).status === 0)
      fail(
        `${basename(path)}: already on ${BASE_REF} and was changed (${status}); add a new migration instead (ENG-400)`,
      );
  }
}
