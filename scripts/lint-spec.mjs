#!/usr/bin/env node
/**
 * Spec lint: checks rule IDs in apps/specs/specs/oxbourse/*.md against each other
 * and against the code. See engineering.md 'Spec lint'.
 *
 * The rule prefixes come only from the `prefixes: [ACC]` front-matter of each spec file
 * (the spec map, ENG-541); the task prefix of tasks.config.json is never one.
 *
 * 1. Duplicate definitions: the same ID defined twice (exit 1).
 * 2. Prefix errors: a malformed, doubly declared or task prefix, a rule whose prefix no
 *    file declares, or one defined outside the file that declares it (exit 1).
 * 3. Withdrawn IDs: an ID that ever was a withdrawn stub (git history of the spec folder)
 *    and now has rule text again, or whose stub was deleted (exit 1).
 * 4. Citations of undefined IDs in code, docs, tasks and spec text (exit 1).
 * 5. Citations of withdrawn IDs in the same places, except on a line that says "withdrawn"
 *    and in applied migrations (exit 1).
 * 6. Uncited IDs per prefix: defined but never cited anywhere (advisory; --verbose lists them).
 *
 * A rule is defined by a bold bullet `- **ACC-1** ...` or a table row whose first
 * cell is the ID (`| ADM-1 |` or `| **ADM-1** |`). Withdrawn stubs count as defined.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { basename, join, relative } from 'node:path';

const ROOT = join(import.meta.dirname, '..');
const SPEC_DIR = join(ROOT, 'apps/specs/specs/oxbourse');
const VERBOSE = process.argv.includes('--verbose');
// Not rule IDs even if a prefix ever collides with them.
const ALLOW = new Set([
  'SHA-1',
  'SHA-256',
  'SHA-512',
  'AES-256',
  'UTF-8',
  'UTF-16',
  'ISO-8601',
  'FNV-1',
  'RFC-3339',
]);
const CODE_EXT = /\.(ts|tsx|vue|rs|sql|js|mjs|sh|toml|yml|yaml|css)$|\.env\.example$|Dockerfile/;
const DOC_EXT = /\.md$/;
const SKIP_DIR = /^(node_modules|target|dist|\.nuxt|\.output|\.expo|\.turbo|\.git)$|generated/;
// Codegen output: the contract is written from the Rust doc comments, which are scanned.
// strip-terms.mjs holds regexes that match spec lines by their ID, not citations.
const SKIP_FILE =
  /\.generated\.|\/__generated__\/|^apps\/rust-api\/openapi\.yaml$|pnpm-lock\.yaml$|^scripts\/strip-terms\.mjs$/;
// An applied migration is never edited (ENG-400), so what it cited when it ran stays.
const APPLIED = /^apps\/rust-api\/migrations\/.*\.sql$/;

const rel = (f) => relative(ROOT, f).replaceAll('\\', '/');
const specFiles = readdirSync(SPEC_DIR)
  .filter((f) => f.endsWith('.md'))
  .map((f) => join(SPEC_DIR, f));

const errors = []; // failures besides duplicate definitions

// Prefixes from the `prefixes: [NTF, MKT]` front-matter of each spec file, which is the spec map
// (ENG-92, ENG-541). The task prefix (tasks.config.json) is never a rule prefix, so a task id
// (`OXB-12.1`) is never read as a rule citation.
let TASK_PREFIX = '';
try {
  TASK_PREFIX =
    JSON.parse(readFileSync(join(ROOT, 'packages/repo-skills/tasks.config.json'), 'utf8')).prefix ?? '';
} catch {
  // no task config: nothing to exclude
}
const owner = new Map(); // prefix -> the spec file that declares it
const contested = new Set(); // prefixes declared by more than one file (reported once, above)
for (const f of specFiles) {
  const front = /^---\r?\n([\s\S]*?)\r?\n---/.exec(readFileSync(f, 'utf8'))?.[1] ?? '';
  if (!/^prefixes:/m.test(front)) continue;
  const list = /^prefixes:\s*\[([^\]]*)\]\s*$/m.exec(front)?.[1];
  if (list === undefined) {
    errors.push(`${rel(f)}  write prefixes as a one-line list: prefixes: [ACC]`);
    continue;
  }
  for (const p of list
    .split(',')
    .map((x) => x.trim().replace(/^['"]|['"]$/g, ''))
    .filter(Boolean)) {
    if (!/^[A-Z]{2,4}$/.test(p)) errors.push(`${rel(f)}  prefix "${p}" is not two to four capitals`);
    else if (p === TASK_PREFIX)
      errors.push(`${rel(f)}  ${p} is the task prefix (tasks.config.json), not a rule prefix`);
    else if (owner.has(p)) {
      errors.push(`${rel(f)}  ${p} is already declared by ${rel(owner.get(p))}`);
      contested.add(p);
    } else owner.set(p, f);
  }
}
const prefixes = new Set(owner.keys());
if (!prefixes.size) {
  console.error(`spec lint: no spec file in ${rel(SPEC_DIR)} declares prefixes in its front-matter`);
  process.exit(1);
}
const P = [...prefixes].join('|');
const CITE = new RegExp(`\\b(${P})-(\\d+)([a-z]?)(?:\\s*(?:\\.\\.|–)\\s*(?:(?:${P})-)?(\\d+)\\b)?`, 'g');
// Any ID-shaped first cell, so a rule whose prefix no file declares is reported, not skipped.
const ANY_ID = '[A-Z]{2,4}-\\d+[a-z]?';
const DEF = new RegExp(
  `^\\s*(?:[-*]\\s+\\*\\*(${ANY_ID})\\*\\*|\\|\\s*(?:\\*\\*)?(${ANY_ID})(?:\\*\\*)?\\s*\\|)`,
);
// A withdrawn stub: `| ACC-110 | (withdrawn → ACC-125) |` or `(withdrawn)` (_index.md *Spec conventions*).
const STUB = /^\s*\(withdrawn\b/i;

// 1. Definitions.
const defs = new Map(); // id -> [loc]
const stubs = new Set(); // ids whose definition is a withdrawn stub
for (const f of specFiles)
  readFileSync(f, 'utf8')
    .split('\n')
    .forEach((line, i) => {
      const m = DEF.exec(line);
      const id = m?.[1] ?? m?.[2];
      if (!id || ALLOW.has(id)) return;
      const loc = `${rel(f)}:${i + 1}`;
      const prefix = id.split('-')[0];
      if (!prefixes.has(prefix)) {
        errors.push(`${loc}  ${id}: no spec file declares ${prefix} in its front-matter prefixes`);
        return;
      }
      if (owner.get(prefix) !== f && !contested.has(prefix))
        errors.push(`${loc}  ${id}: ${prefix} is declared by ${rel(owner.get(prefix))}`);
      defs.set(id, [...(defs.get(id) ?? []), loc]);
      if (STUB.test(line.slice(m.index + m[0].length))) stubs.add(id);
    });

// Withdrawn IDs (ENG-540): an ID that is, or ever was, a withdrawn stub in the git history of the
// spec folder stays a stub. A stub rewritten with new rule text, or deleted, fails; an ID whose
// prefix left the spec map (its file was removed) is skipped. --no-renames: a moved spec folder
// shows its stubs as added lines under the new path.
const everWithdrawn = new Set();
let history = true;
try {
  const log = execFileSync(
    'git',
    [
      'log',
      '--format=',
      '-p',
      '--no-color',
      '--no-ext-diff',
      '--no-renames',
      '-G',
      '[(]withdrawn',
      '--',
      rel(SPEC_DIR),
    ],
    { cwd: ROOT, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024, stdio: ['ignore', 'pipe', 'ignore'] },
  );
  for (const line of log.split('\n')) {
    if (!line.startsWith('+') || line.startsWith('+++')) continue;
    const m = DEF.exec(line.slice(1));
    const id = m?.[1] ?? m?.[2];
    if (id && STUB.test(line.slice(1 + m.index + m[0].length))) everWithdrawn.add(id);
  }
} catch {
  history = false; // no git or no history: only the current stubs are known
}
const reused = [];
for (const id of [...everWithdrawn].sort()) {
  if (!prefixes.has(id.split('-')[0])) continue;
  if (!defs.has(id)) reused.push(`${id}  its withdrawn stub was deleted: put back | ${id} | (withdrawn) |`);
  else if (!stubs.has(id))
    reused.push(`${defs.get(id)[0]}  ${id} was withdrawn: give the new rule the next free number`);
}

// 2. Citations: expand ranges (ACC-30..32, ACC-30..ACC-32) to every ID in between.
// Range ends must exist; IDs inside a range only count as cited (gaps are not errors).
function* citations(line) {
  for (const m of line.matchAll(CITE)) {
    const [, p, a, sfx, b] = m;
    if (ALLOW.has(`${p}-${a}`)) continue;
    if (b && !sfx && +b > +a && +b - +a < 100)
      for (let n = +a; n <= +b; n++) yield [`${p}-${n}`, n === +a || n === +b];
    else yield [`${p}-${a}${sfx}`, true];
  }
}
const cited = new Set();
const undefinedCites = [];
const withdrawnCites = [];
// A line that says "withdrawn" is telling the history of the ID, not relying on the rule.
const HISTORY = /withdrawn/i;
const scan = (file, line, i, kind) => {
  for (const [id, mustExist] of citations(line)) {
    cited.add(id);
    if (!mustExist) continue;
    if (!defs.has(id)) undefinedCites.push(`${kind} ${rel(file)}:${i + 1}  ${id}`);
    else if (stubs.has(id) && !HISTORY.test(line) && !APPLIED.test(rel(file)))
      withdrawnCites.push(`${kind} ${rel(file)}:${i + 1}  ${id}`);
  }
};
const scanFile = (p, kind) =>
  readFileSync(p, 'utf8')
    .split('\n')
    .forEach((l, i) => scan(p, l, i, kind));
function walk(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIR.test(e.name)) continue;
    const p = join(dir, e.name);
    if (p === SPEC_DIR) continue; // scanned below, without the defining ID
    if (e.isDirectory()) walk(p);
    else if (!SKIP_FILE.test(rel(p))) {
      if (CODE_EXT.test(e.name)) scanFile(p, 'code');
      else if (DOC_EXT.test(e.name)) scanFile(p, 'docs');
    }
  }
}
for (const dir of ['apps', 'packages', 'scripts', 'docs']) walk(join(ROOT, dir));
for (const e of readdirSync(ROOT, { withFileTypes: true }))
  if (e.isFile() && DOC_EXT.test(e.name)) scanFile(join(ROOT, e.name), 'docs');
for (const f of specFiles)
  readFileSync(f, 'utf8')
    .split('\n')
    .forEach((line, i) => {
      const m = DEF.exec(line); // drop the defining ID itself, keep the rest of the line
      scan(f, m ? line.replace(m[1] ?? m[2], '') : line, i, 'spec');
    });

// Report.
const dups = [...defs].filter(([, locs]) => locs.length > 1);
console.log(`spec lint: ${defs.size} rules defined (${stubs.size} withdrawn)`);
console.log(`spec map: ${[...owner].map(([p, f]) => `${p} ${basename(f)}`).join(', ')}\n`);
console.log(`1. Duplicate definitions: ${dups.length}`);
for (const [id, locs] of dups) console.log(`   ${id}  ${locs.join('  ')}`);
console.log(`\n2. Prefix errors: ${errors.length}`);
for (const e of errors) console.log(`   ${e}`);
console.log(
  `\n3. Withdrawn IDs reused or deleted: ${reused.length}${history ? '' : ' (no git history, not checked)'}`,
);
for (const u of reused) console.log(`   ${u}`);
console.log(`\n4. Citations of undefined IDs: ${undefinedCites.length}`);
for (const u of undefinedCites) console.log(`   ${u}`);
console.log(`\n5. Citations of withdrawn IDs: ${withdrawnCites.length}`);
for (const u of withdrawnCites) console.log(`   ${u}`);
console.log('\n6. Uncited IDs per prefix\n   prefix  uncited / defined');
for (const p of prefixes) {
  const ids = [...defs.keys()].filter((id) => id.startsWith(`${p}-`));
  if (!ids.length) continue;
  const unc = ids.filter((id) => !cited.has(id));
  console.log(`   ${p.padEnd(6)}  ${String(unc.length).padStart(4)} / ${ids.length}`);
  if (VERBOSE && unc.length) console.log(`           ${unc.join(' ')}`);
}
const failed = [dups, errors, reused, undefinedCites, withdrawnCites].some((list) => list.length);
process.exit(failed ? 1 : 0);
