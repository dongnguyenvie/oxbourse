#!/usr/bin/env node
// OpenAPI schema-name collision report (RB-1.17). utoipa registers a component under the type's
// name (or `#[schema(as = ...)]`), and two types with one name overwrite each other silently, so
// the contract would describe only one of them. Scans the Rust sources for `ToSchema` types and
// fails when one component name is declared twice. It also enforces the body names of ENG-58 /
// ENG-592 (OXB-14.15): every request body component is `FooBarRequest`, and no component is
// named `*InputBody` or `*OutputBody` (a response body is `FooBarResponse`).
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const crates = join(app, 'crates');

function* rustFiles(dir) {
  for (const e of readdirSync(dir)) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) yield* rustFiles(p);
    else if (e.endsWith('.rs')) yield p;
  }
}

const declared = new Map(); // component name -> [file:line]
for (const file of rustFiles(crates)) {
  const lines = readFileSync(file, 'utf8').split('\n');
  for (let i = 0; i < lines.length; i++) {
    if (!/derive\([^)]*\bToSchema\b/.test(lines[i])) continue;
    // The attributes and the item sit within the next few lines.
    let alias;
    for (let j = i; j < Math.min(i + 12, lines.length); j++) {
      const as = lines[j].match(/#\[schema\([^)]*\bas\s*=\s*([\w:]+)/);
      if (as) alias = as[1].split('::').pop();
      const m = lines[j].match(/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+(\w+)/);
      if (m) {
        const name = alias ?? m[1];
        const at = `${relative(app, file)}:${j + 1}`;
        declared.set(name, [...(declared.get(name) ?? []), at]);
        break;
      }
    }
  }
}

const names = new Map(); // Rust type name -> component name
const requestBodies = []; // [component or type name, file:line]
for (const file of rustFiles(crates)) {
  const lines = readFileSync(file, 'utf8').split('\n');
  lines.forEach((line, i) => {
    const t = line.match(/^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+(\w+)/);
    if (t) {
      let alias;
      for (let j = Math.max(0, i - 6); j < i; j++) {
        const as = lines[j].match(/#\[schema\([^)]*\bas\s*=\s*([\w:]+)/);
        if (as) alias = as[1].split('::').pop();
        if (/^\s*(pub .*)?(struct|enum|fn)\s/.test(lines[j])) alias = undefined;
      }
      names.set(t[1], alias ?? t[1]);
    }
    const r = line.match(/\brequest_body\s*=\s*(?:\(content\s*=\s*)?([\w:]+)/);
    if (r) requestBodies.push([r[1].split('::').pop(), `${relative(app, file)}:${i + 1}`]);
  });
}
const bad = [];
for (const [n, at] of requestBodies) {
  const c = names.get(n) ?? n;
  if (!c.endsWith('Request')) bad.push(`${at}: request body ${c} must be named FooBarRequest (ENG-58)`);
}
for (const [c, at] of declared) {
  if (/(InputBody|OutputBody)$/.test(c))
    bad.push(`${at[0]}: ${c} must be FooBarRequest / FooBarResponse (ENG-58)`);
}
if (bad.length) {
  console.error(`check:schema-names: ${bad.length} body name(s) break ENG-58`);
  for (const b of bad) console.error(`- ${b}`);
  process.exit(1);
}

const dup = [...declared].filter(([, at]) => at.length > 1);
if (dup.length) {
  console.error(`check:schema-names: ${dup.length} OpenAPI schema name(s) declared more than once`);
  for (const [n, at] of dup) console.error(`- ${n}: ${at.join(', ')}`);
  process.exit(1);
}
console.log(`check:schema-names: ${declared.size} OpenAPI schema name(s), no collision`);
