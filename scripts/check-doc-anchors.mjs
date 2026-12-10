#!/usr/bin/env node
/**
 * Every `[text](../../path/to/file.ts:123)` citation in the docs must point at a
 * line that exists, and every repo path an agent doc names must exist (ENG-536,
 * `doc-paths.mjs`).
 *
 * Docs that cite code by line number go stale on the first refactor that moves
 * the code. A line number is a claim about the code, and an unchecked claim rots;
 * this script is the check.
 *
 * Two modes, and the difference matters.
 *
 * The default answers "does this line exist". It is cheap, exact, and gates CI.
 * What it cannot answer is whether the line still says what the prose claims —
 * a refactor that shifts a file by twenty lines leaves every citation resolving
 * happily to the wrong code. That failure is invisible here by construction,
 * and pretending otherwise would make a green run mean less than it does.
 *
 * `--since <ref>` is the partial answer to that. For every anchor whose target
 * file changed since `<ref>`, it reports the citation for a human to re-read.
 * It deliberately does not guess whether the anchor is still right — it says
 * "this PR moved code these lines point at", which is a fact, and leaves the
 * judgement where it belongs. Noisy by design on a large refactor; that noise
 * is the signal.
 *
 * Usage:
 *   node scripts/check-doc-anchors.mjs                  # all docs, existence only
 *   node scripts/check-doc-anchors.mjs docs/foo         # one directory or file
 *   node scripts/check-doc-anchors.mjs --since HEAD     # + what this diff disturbed
 *
 * Exits 1 when any anchor is unresolvable or a named path is missing. `--since` never fails the run on its
 * own: it is a review prompt, not a verdict.
 */
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs';
import { basename, dirname, join, normalize, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { agentDocs, missingPaths } from './doc-paths.mjs';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * A citation the author marked as intentionally historical — it names a file a
 * past commit deleted, and rewriting it would erase the record of why a
 * decision was made. Marked in the prose, not here, so the exemption travels
 * with the sentence that needs it.
 *
 * The marker exempts the **file it names**, anywhere in the same document,
 * rather than only the line it sits on. Documents introduce a deleted file once
 * — "`foo.constant.ts:24` *(file đã xoá)*" — and then cite it several times in
 * the evidence that follows; requiring the marker on every one of those lines
 * would be noise the author would reasonably stop writing.
 */
const HISTORICAL_MARKER = '*(file đã xoá)*';

const ANCHOR = /\]\((\.{1,2}\/[^):]+?):(\d+)\)/g;

function markdownFilesUnder(target) {
  const full = resolve(REPO_ROOT, target);
  if (!existsSync(full)) return [];
  if (statSync(full).isFile()) return full.endsWith('.md') ? [full] : [];
  return readdirSync(full).flatMap((entry) => markdownFilesUnder(join(full, entry)));
}

function lineCount(path) {
  return readFileSync(path, 'utf8').split('\n').length;
}

const argv = process.argv.slice(2);
const sinceAt = argv.indexOf('--since');
const since = sinceAt !== -1 ? (argv[sinceAt + 1] ?? null) : null;

if (sinceAt !== -1 && since === null) {
  process.stdout.write('--since needs a git ref, e.g. --since HEAD\n');
  process.exit(2);
}

// Indices to drop, computed explicitly. Filtering on `i !== sinceAt + 1` looks
// equivalent and is not: with no `--since` the index is -1, so the predicate
// becomes `i !== 0` and silently eats the first target. Every documented
// single-target invocation then scanned the whole tree and reported success.
const consumed = new Set(sinceAt === -1 ? [] : [sinceAt, sinceAt + 1]);
const targets = argv.filter((_, i) => !consumed.has(i));

for (const target of targets) {
  if (target.startsWith('-')) {
    process.stdout.write(`Unknown option ${target}\n`);
    process.exit(2);
  }
}

/** Repo-relative paths the working tree changed since `ref`. Empty when unknown. */
function changedSince(ref) {
  try {
    const out = execFileSync('git', ['diff', '--name-only', ref], { cwd: REPO_ROOT, encoding: 'utf8' });
    return new Set(out.split('\n').filter(Boolean));
  } catch {
    process.stdout.write(`Could not diff against ${ref}; skipping drift report.\n`);
    return new Set();
  }
}
const requested = targets.length ? targets : ['docs'];

for (const target of requested) {
  if (!existsSync(resolve(REPO_ROOT, target))) {
    process.stdout.write(`No such path: ${target}\n`);
    process.exit(2);
  }
}

const files = requested.flatMap(markdownFilesUnder);

// A target that exists but holds no markdown is still a mistake worth failing
// on: silence from this script must mean "checked and clean", never "found
// nothing to check".
if (files.length === 0) {
  process.stdout.write(`No markdown found under: ${requested.join(', ')}\n`);
  process.exit(2);
}

const disturbedFiles = since ? changedSince(since) : new Set();

let checked = 0;
const failures = [];
const disturbed = [];

for (const file of files) {
  const text = readFileSync(file, 'utf8');
  const lines = text.split('\n');

  // Basenames this document declares deleted, from every line carrying the
  // marker. Collected up front so a marker can precede the citations it covers.
  const historical = new Set(
    lines
      .filter((line) => line.includes(HISTORICAL_MARKER))
      .flatMap((line) => [...line.matchAll(/`?([\w.-]+\.(?:ts|tsx|mjs|js|vue))/g)].map((m) => m[1])),
  );

  for (const [index, line] of lines.entries()) {
    for (const match of line.matchAll(ANCHOR)) {
      const [, relPath, rawLine] = match;
      const target = normalize(join(dirname(file), relPath));
      // Exempt only a file that is genuinely gone. The marker names a deleted
      // file, so applying it to one that still exists would silence a live
      // citation that merely shares a basename — which is how an exemption
      // written for one line quietly covers a whole directory.
      if (historical.has(basename(target)) && !existsSync(target)) continue;
      checked += 1;

      if (!existsSync(target)) {
        failures.push({ file, line: index + 1, anchor: match[0], reason: 'file does not exist' });
        continue;
      }
      // git prints '/' on every OS; path.relative returns '\' on Windows.
      if (disturbedFiles.has(relative(REPO_ROOT, target).split(sep).join('/'))) {
        disturbed.push({ file, line: index + 1, anchor: match[0] });
      }
      const available = lineCount(target);
      if (Number(rawLine) > available) {
        failures.push({
          file,
          line: index + 1,
          anchor: match[0],
          reason: `line ${rawLine} past end of file (${available} lines)`,
        });
      }
    }
  }
}

const short = (p) => relative(REPO_ROOT, p);

function reportDisturbed() {
  if (!since) return;
  if (disturbed.length === 0) {
    process.stdout.write(`No doc anchor points into a file changed since ${since}.\n`);
    return;
  }
  const byFile = new Map();
  for (const d of disturbed) byFile.set(short(d.file), (byFile.get(short(d.file)) ?? 0) + 1);
  process.stdout.write(
    `\n${disturbed.length} anchors point into files changed since ${since}. They still resolve, ` +
      'but the lines they name may have moved — re-read them:\n',
  );
  for (const [file, count] of [...byFile].sort((a, b) => b[1] - a[1])) {
    process.stdout.write(`  ${file}  (${count})\n`);
  }
}

// With no target, paths are checked in every agent doc, not only `docs/`.
const missing = missingPaths(REPO_ROOT, targets.length ? files : agentDocs(REPO_ROOT));
if (missing.length > 0) {
  process.stdout.write(`${missing.length} paths named in docs do not exist:\n\n`);
  for (const m of missing) process.stdout.write(`  ${short(m.file)}:${m.line}  ${m.path}\n`);
  process.stdout.write(
    '\nFix the path, or declare it in a `<!-- check:docs absent: <prefix> -->` comment ' +
      'if the doc names it on purpose.\n\n',
  );
}

if (failures.length === 0) {
  process.stdout.write(`${checked} doc anchors checked, all resolve.\n`);
  reportDisturbed();
  process.exit(missing.length === 0 ? 0 : 1);
}

process.stdout.write(`${failures.length} of ${checked} doc anchors do not resolve:\n\n`);
for (const f of failures) {
  process.stdout.write(`  ${short(f.file)}:${f.line}\n    ${f.anchor}\n    ${f.reason}\n`);
}
process.stdout.write(
  '\nA line number is a claim about the code. Re-anchor it, or mark the citation ' +
    `${HISTORICAL_MARKER} if it deliberately names a deleted file.\n`,
);
reportDisturbed();
process.exit(1);
