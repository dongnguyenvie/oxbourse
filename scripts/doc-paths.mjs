/**
 * A repo path an agent doc names must exist (ENG-536): backticked paths and relative links.
 */
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

const BACKTICKED = /`((?:apps|packages|docs|scripts|crates)\/[^`\s]*)`/g;
const LINK = /\]\((\.{1,2}\/[^)\s]*)\)/g;
const PATTERN = /[<>*{}$…|]|NNNN/;
const ABSENT = /<!--\s*check:docs absent:\s*([^>]*?)\s*-->/g;
/** The folders a backticked path may be written from, besides the doc's own. */
const BASES = ['.', 'apps/rust-api', 'apps/web'];

/** `docs/`, and each `CLAUDE.md`, `AGENTS.md` and `README.md` of the root, apps and packages. */
export function agentDocs(root) {
  const folders = ['.'];
  for (const group of ['apps', 'packages']) {
    const dir = join(root, group);
    if (existsSync(dir)) folders.push(...readdirSync(dir).map((name) => join(group, name)));
  }
  const entries = folders
    .flatMap((folder) => ['CLAUDE.md', 'AGENTS.md', 'README.md'].map((f) => join(root, folder, f)))
    .filter((file) => existsSync(file));
  return [...markdownUnder(join(root, 'docs')), ...entries];
}

function markdownUnder(path) {
  if (!existsSync(path)) return [];
  if (statSync(path).isFile()) return path.endsWith('.md') ? [path] : [];
  return readdirSync(path).flatMap((entry) => markdownUnder(join(path, entry)));
}

function gitIgnored(root, path) {
  try {
    execFileSync('git', ['check-ignore', '--quiet', '--no-index', path], { cwd: root, stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

/** `{ file, line, path }` for each path `files` name that is not in the tree. */
export function missingPaths(root, files) {
  const missing = [];
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    const absent = [...text.matchAll(ABSENT)].flatMap((m) => m[1].split(/\s+/));
    for (const [index, line] of text.split('\n').entries()) {
      const named = [
        ...[...line.matchAll(BACKTICKED)].map((m) => ({ path: m[1], bases: [...BASES, dirname(file)] })),
        ...[...line.matchAll(LINK)].map((m) => ({ path: m[1], bases: [dirname(file)] })),
      ];
      for (const { path, bases } of named) {
        if (PATTERN.test(path)) continue;
        // `file.rs:12`, `page.md#section` and `folder/` name the file or folder.
        const bare = path
          .replace(/#.*$/, '')
          .replace(/:[\d,-]+$/, '')
          .replace(/\/+$/, '');
        if (absent.some((prefix) => bare === prefix || bare.startsWith(`${prefix}/`))) continue;
        const candidates = bases.map((base) => resolve(root, base, bare));
        // The spec hub links a page without its `.md`.
        if (candidates.some((c) => existsSync(c) || existsSync(`${c}.md`))) continue;
        if (candidates.some((c) => gitIgnored(root, relative(root, c)))) continue;
        missing.push({ file, line: index + 1, path });
      }
    }
  }
  return missing;
}
