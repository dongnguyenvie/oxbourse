/**
 * Go source edits for the `api:*` targets. The generators write gofmt-shaped code and `Plan` runs
 * `gofmt -w` on every Go file it touches, so these helpers only have to put things in the right place.
 */
import { GenError } from './names.mjs';

/** The import group of a path: 0 standard library, 1 third party, 2 this module (`api/…`). */
const groupOf = (path) => (path.startsWith('api/') ? 2 : path.split('/')[0].includes('.') ? 1 : 0);

/**
 * Adds `import [alias ]"path"` to a Go file, in its goimports group (std, third party, `api`; the
 * repo's `local-prefixes`). Idempotent: an import of the same path is left alone.
 */
export function addGoImport(text, path, alias = '') {
  const spec = `${alias ? `${alias} ` : ''}"${path}"`;
  if (new RegExp(`^\\s*(\\w+\\s+)?"${path.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&')}"\\s*$`, 'm').test(text))
    return text;
  const block = text.match(/^import \(\n([\s\S]*?)^\)\n/m);
  if (!block) {
    const single = text.match(/^import ((\w+ )?"[^"]+")\n/m);
    if (single) return addGoImport(text.replace(single[0], `import (\n\t${single[1]}\n)\n`), path, alias);
    const pkg = text.match(/^package \w+\n/m);
    if (!pkg) throw new GenError('no package clause');
    const at = pkg.index + pkg[0].length;
    return `${text.slice(0, at)}\nimport ${spec}\n${text.slice(at)}`;
  }
  const groups = block[1]
    .replace(/\n$/, '')
    .split(/\n\s*\n/)
    .map((g) => g.split('\n').filter((l) => l.trim()));
  const want = groupOf(path);
  const of = (g) =>
    groupOf(
      g[0]
        .trim()
        .replace(/^\w+\s+/, '')
        .replace(/"/g, ''),
    );
  const existing = groups.find((g) => of(g) === want);
  if (existing) existing.push(`\t${spec}`);
  else {
    groups.push([`\t${spec}`]);
    groups.sort((a, b) => of(a) - of(b));
  }
  const body = groups.map((g) => g.join('\n')).join('\n\n');
  return text.replace(block[0], `import (\n${body}\n)\n`);
}

/**
 * Inserts `lines` right above the `// gen:<name>` marker line (keeping its indent). `present(text)`
 * skips the insert. A missing marker is an error that says where to add it.
 */
export function insertAtMarker(text, marker, lines, { file, present } = {}) {
  if (present?.(text)) return text;
  const re = new RegExp(`^([\\t ]*)// gen:${marker}\\s*$`, 'm');
  const m = text.match(re);
  if (!m)
    throw new GenError(
      `${file ?? 'the file'} has no "// gen:${marker}" marker: add the line where generated code goes, then rerun`,
    );
  const indent = m[1];
  const block = [].concat(lines).flatMap((l) => l.split('\n'));
  const insert = block.map((l) => (l ? `${indent}${l}` : '')).join('\n');
  return `${text.slice(0, m.index)}${insert}\n${text.slice(m.index)}`;
}
