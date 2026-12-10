#!/usr/bin/env node
// Structure check for apps/rust-api (ENG-581, ENG-582, ENG-595, ENG-600; RB-1.21).
// Reads `cargo metadata` (no build, no network) and the module source folders, and fails on any
// crate edge, crate name or module layout the rules do not allow. Rules are data: add a row to
// EDGE_RULES / LAYER_RULES below and nothing else.
//
// Why a Node script and not a bin crate: no extra crate to compile before the gate, no
// dependency to pin (ENG-597), and the repo's other structure checks (web) are Node too.
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ownerOf } from '../table-owners.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

// ---- Rules as data ----------------------------------------------------------------------------

// Crate kinds, from the folder under crates/. `port` is a modules/<m>_port folder.
// Name prefix of the crate per kind (ENG-595; the workspace uses oxb_mod_ for modules).
const KINDS = {
  bin: { group: 'bins', prefix: 'oxb_bin_' },
  kernel: { group: 'kernel', prefix: 'oxb_kernel_' },
  infra: { group: 'infra', prefix: 'oxb_infra_' },
  engine: { group: 'engines', prefix: 'oxb_engine_' },
  module: { group: 'modules', prefix: 'oxb_mod_' },
  port: { group: 'modules', prefix: 'oxb_mod_' },
  app: { group: 'app', prefix: 'oxb_app', single: true },
};

// from kind -> kinds it may depend on (ENG-581). Same rules for dev-dependencies, except that
// kernel/testkit may be a dev-dependency of anyone. `own-port` / `other-port` are about ports.
const EDGE_RULES = [
  {
    from: 'bin',
    to: ['app', 'kernel', 'infra', 'engine'],
    why: 'bins/* depend on app, kernel, infra and engines only',
  },
  {
    from: 'app',
    to: ['module', 'port', 'other-port', 'kernel', 'infra', 'engine'],
    why: 'app wires modules, ports, infra, engines and kernel',
  },
  {
    from: 'module',
    to: ['own-port', 'other-port', 'kernel', 'infra', 'engine'],
    why: "a module depends on kernel/*, infra/*, engines/* and other modules' *_port, never on another module, app or bins",
  },
  {
    from: 'port',
    to: ['kernel'],
    why: 'a *_port crate depends on kernel/* (and serde) only, never on a module or infra',
  },
  {
    from: 'infra',
    to: ['kernel', 'infra'],
    why: 'infra/* depends on kernel/* (and sibling infra components), never on modules/* or app',
  },
  { from: 'kernel', to: ['kernel'], why: 'kernel/* depends on kernel/* only' },
  {
    from: 'engine',
    to: ['kernel', 'engine'],
    why: 'engines/* are pure: kernel/* and sibling engines only (SPT-1)',
  },
];
// The testkit boots components for tests: kernel and infra, never modules/app (cycle).
const TESTKIT = 'oxb_kernel_testkit';
const TESTKIT_MAY_USE = ['kernel', 'infra'];
// kernel/platform holds Deps (one Arc<dyn Trait> per infra component) and the Module trait.
const PLATFORM = 'oxb_kernel_platform';
const PLATFORM_MAY_USE = ['kernel', 'infra'];

// External crates a *_port may use besides kernel (ENG-583: DTOs and topics, no logic, no I/O).
const PORT_EXTERNAL_ALLOWED = ['serde', 'serde_json', 'uuid', 'chrono', 'utoipa'];

// Module src/ layout (ENG-582).
const MODULE_LAYERS = ['domain', 'app', 'infra', 'http'];
// layer -> import pattern it must not contain (checked on non-comment lines).
const LAYER_RULES = [
  {
    layer: 'domain',
    re: /\b(crate::(app|infra|http)\b|axum\b|sqlx\b|utoipa\b)/,
    rule: 'domain imports no layer and no I/O library (ENG-582)',
  },
  {
    layer: 'app',
    re: /\b(crate::http\b|axum\b|utoipa\b|sqlx\b)/,
    rule: 'app never imports axum, utoipa, sqlx or http (ENG-582)',
  },
  { layer: 'infra', re: /\bcrate::http\b/, rule: 'infra and http never import each other (ENG-582)' },
  { layer: 'http', re: /\bcrate::infra\b/, rule: 'infra and http never import each other (ENG-582)' },
];
// A pub / pub(crate) fn in infra/ is what app/ may call (ENG-582 own store calls): its signature
// names oxb_kernel_db handles, domain types and plain rows, never a sqlx type, so app stays
// sqlx-free. Signatures are read up to the body or the `;`, across lines.
const INFRA_PUB_FN = /^[ \t]*pub(?:\(crate\))?[ \t]+(?:async[ \t]+)?fn[ \t]+(\w+)[^{;]*/gm;
const SQLX_TYPE = /\b(?:sqlx::|PgPool\b|PgConnection\b|PgRow\b|Postgres\b|Transaction\s*<)/;
const HTTP_SPECIAL_FILES = ['mod', 'routes', 'schemas'];
const SNAKE = /^[a-z][a-z0-9]*(_[a-z0-9]+)*$/;

// ---- Helpers ----------------------------------------------------------------------------------

const errors = [];
const fail = (crate, what, rule) => errors.push({ crate, what, rule });
// Paths are compared and printed with '/' on every OS: path.relative returns '\' on Windows.
const posixPath = (p) => p.split(sep).join('/');
const rel = (p) => posixPath(relative(root, p));

const meta = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--offline'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  }),
);

function classify(pkg) {
  const parts = posixPath(relative(join(root, 'crates'), dirname(pkg.manifest_path))).split('/');
  const [group, folder] = parts;
  if (group === 'app' && parts.length === 1) return { kind: 'app', folder: 'app' };
  if (parts.length !== 2) return { kind: null, folder };
  const hit = Object.entries(KINDS).find(
    ([kind, k]) => k.group === group && kind !== 'port' && kind !== 'app',
  );
  if (!hit) return { kind: null, folder };
  const kind = hit[0] === 'module' && folder.endsWith('_port') ? 'port' : hit[0];
  return { kind, folder };
}

const crates = new Map(); // name -> { pkg, kind, folder, dir }
for (const pkg of meta.packages) {
  crates.set(pkg.name, { pkg, ...classify(pkg), dir: dirname(pkg.manifest_path) });
}

// ---- Rule: crate placement and naming (ENG-580, ENG-595) --------------------------------------

for (const [name, c] of crates) {
  const where = rel(c.dir);
  if (!c.kind) {
    fail(
      name,
      where,
      'a crate lives in crates/{bins,kernel,infra,modules,engines}/<name> or crates/app (ENG-580)',
    );
    continue;
  }
  if (c.kind !== 'app' && !SNAKE.test(c.folder)) fail(name, where, 'crate folders are snake_case (ENG-595)');
  const k = KINDS[c.kind];
  const want = k.single ? k.prefix : k.prefix + c.folder;
  if (name !== want) fail(name, where, `crate name must be ${want} (oxb_<group>_<folder>, ENG-595)`);
  if (c.kind === 'port') {
    const owner = c.folder.slice(0, -'_port'.length);
    if (!crates.has(KINDS.module.prefix + owner))
      fail(name, where, `a *_port crate needs its module crates/modules/${owner} (ENG-583)`);
  }
}

// ---- Rule: dependency edges (ENG-581) ---------------------------------------------------------

function edgeTarget(from, to) {
  if (to.kind === 'port') {
    const owner = to.folder.slice(0, -'_port'.length);
    return from.kind === 'module' && from.folder === owner ? 'own-port' : 'other-port';
  }
  return to.kind;
}

for (const [name, from] of crates) {
  if (!from.kind) continue;
  for (const dep of from.pkg.dependencies) {
    const to = crates.get(dep.name);
    const dev = dep.kind === 'dev';
    const tag = dev ? ' (dev)' : '';
    if (!to) {
      if (from.kind === 'port' && !dev && !PORT_EXTERNAL_ALLOWED.includes(dep.name)) {
        fail(
          name,
          `depends on external crate ${dep.name}`,
          `a *_port crate has DTOs only: allowed ${PORT_EXTERNAL_ALLOWED.join(', ')} (ENG-583)`,
        );
      }
      continue;
    }
    if (!to.kind) continue;
    if (dep.name === TESTKIT) {
      if (!dev)
        fail(
          name,
          `depends on ${dep.name} in [dependencies]`,
          'kernel/testkit is a [dev-dependencies] entry only (ENG-581)',
        );
      continue;
    }
    if (name === TESTKIT) {
      if (!TESTKIT_MAY_USE.includes(to.kind))
        fail(
          name,
          `depends on ${dep.name} (${to.kind})`,
          'testkit depends on kernel/* and infra/* only (a module or app would be a cycle)',
        );
      continue;
    }
    if (name === PLATFORM && !dev) {
      if (!PLATFORM_MAY_USE.includes(to.kind))
        fail(
          name,
          `depends on ${dep.name} (${to.kind})`,
          'kernel/platform depends on kernel/* and infra/* only (ENG-581)',
        );
      continue;
    }
    if (to.kind === 'bin') {
      fail(name, `depends on ${dep.name}${tag}`, 'nothing depends on bins/* (ENG-581)');
      continue;
    }
    if (to.kind === 'app' && from.kind !== 'bin') {
      fail(name, `depends on ${dep.name}${tag}`, 'only bins/* depend on app (ENG-581)');
      continue;
    }
    const rule = EDGE_RULES.find((r) => r.from === from.kind);
    if (!rule.to.includes(edgeTarget(from, to))) {
      fail(name, `depends on ${dep.name}${tag}`, `${rule.why} (ENG-581)`);
    }
  }
}

// ---- Rule: module folder layout (ENG-582) -----------------------------------------------------

const list = (dir) => (existsSync(dir) ? readdirSync(dir) : []);
const isDir = (p) => existsSync(p) && statSync(p).isDirectory();
const stem = (f) => f.replace(/\.rs$/, '');

function rsFiles(dir) {
  const out = [];
  for (const f of list(dir)) {
    const p = join(dir, f);
    if (isDir(p)) out.push(...rsFiles(p));
    else if (f.endsWith('.rs')) out.push(p);
  }
  return out;
}

const code = (file) =>
  readFileSync(file, 'utf8')
    .split('\n')
    .map((l, i) => [i + 1, l])
    .filter(([, l]) => !l.trim().startsWith('//'));

for (const [name, c] of crates) {
  if (!c.kind) continue;
  const src = join(c.dir, 'src');
  for (const f of rsFiles(src)) {
    const base = stem(basename(f));
    if (!SNAKE.test(base)) fail(name, rel(f), 'files and modules are snake_case (ENG-595)');
  }
  if (c.kind !== 'module') continue;

  if (!existsSync(join(src, 'lib.rs')))
    fail(name, rel(join(src, 'lib.rs')), 'a module has src/lib.rs (the Module, ENG-582)');
  for (const entry of list(src)) {
    if (entry === 'lib.rs') continue;
    if (!MODULE_LAYERS.includes(stem(entry)))
      fail(name, `src/${entry}`, `module src/ holds lib.rs and ${MODULE_LAYERS.join(', ')} only (ENG-582)`);
  }
  for (const layer of MODULE_LAYERS) {
    const dir = join(src, layer);
    const files = isDir(dir) ? rsFiles(dir) : existsSync(`${dir}.rs`) ? [`${dir}.rs`] : [];
    for (const f of files) {
      for (const [n, line] of code(f)) {
        for (const r of LAYER_RULES.filter((x) => x.layer === layer)) {
          if (r.re.test(line)) fail(name, `${rel(f)}:${n}  ${line.trim()}`, r.rule);
        }
      }
    }
  }
  // The infra functions app/ calls take no sqlx type (ENG-582 own store calls).
  const infraDir = join(src, 'infra');
  const infraFiles = isDir(infraDir)
    ? rsFiles(infraDir)
    : existsSync(`${infraDir}.rs`)
      ? [`${infraDir}.rs`]
      : [];
  for (const f of infraFiles) {
    const text = code(f)
      .map(([, l]) => l)
      .join('\n');
    for (const m of text.matchAll(INFRA_PUB_FN)) {
      if (SQLX_TYPE.test(m[0]))
        fail(
          name,
          `${rel(f)} fn ${m[1]}`,
          'an infra function app/ may call names no sqlx type, only oxb_kernel_db handles (ENG-582)',
        );
    }
  }
  // One operation per file in http/: at most one #[utoipa::path] per file, none in the shared files.
  const http = join(src, 'http');
  for (const f of isDir(http) ? rsFiles(http) : []) {
    const base = stem(basename(f));
    const n = code(f).filter(([, l]) => /#\[utoipa::path\b/.test(l)).length;
    if (n > 1) fail(name, `${rel(f)} has ${n} operations`, 'http/ has one file per operation (ENG-582)');
    if (n > 0 && HTTP_SPECIAL_FILES.includes(base))
      fail(
        name,
        `${rel(f)} declares an operation`,
        'routes.rs, schemas.rs and mod.rs hold no operation (ENG-582)',
      );
  }
  // app/ is flat: one use case per file.
  const app = join(src, 'app');
  for (const f of isDir(app) ? list(app) : []) {
    if (isDir(join(app, f)))
      fail(name, `src/app/${f}/`, 'app/ is a flat folder, one use case per file (ENG-582)');
  }
}

// ---- Rule: SQL that sorts or filters past an index (ENG-600) ---------------------------------

// A file that selects `col::text AS name` (or `col::text`, named `col`) and then sorts by the bare
// `name` sorts by that text output column, not the indexed column: Postgres resolves a bare
// ORDER BY / DISTINCT ON name to an output column first. And `col::text = ANY($1)` compares an
// expression that no index on `col` serves; bind a typed array (`col = ANY($1::uuid[])`).
const TEXT_OUTPUT =
  /\b(?:[a-z_]\w*\.)?([a-z_]\w*)::text(?:\s+AS\s+([a-z_]\w*))?(?=\s*(?:,|\bFROM\b|"|\\|$))/gi;
const SORT_LIST =
  /\bORDER\s+BY\s+([\s\S]*?)(?=\bLIMIT\b|\bOFFSET\b|\bFOR\b|\)|"|;|$)|\bDISTINCT\s+ON\s*\(([^)]*)\)/gi;
const TEXT_ANY = /\b[a-z_]\w*::text\s*(?:=|<>|!=)\s*(?:ANY|ALL)\s*\(/gi;

for (const [name, c] of crates) {
  if (!c.kind) continue;
  for (const f of rsFiles(join(c.dir, 'src'))) {
    const text = readFileSync(f, 'utf8')
      .split('\n')
      .map((l) => (l.trim().startsWith('//') ? '' : l))
      .join('\n');
    const lineOf = (i) => text.slice(0, i).split('\n').length;
    const outputs = new Set();
    for (const m of text.matchAll(TEXT_OUTPUT)) outputs.add((m[2] ?? m[1]).toLowerCase());
    for (const m of text.matchAll(SORT_LIST)) {
      for (const raw of (m[1] ?? m[2]).split(',')) {
        const item = raw
          .replace(/\\/g, ' ')
          .replace(/\b(ASC|DESC|NULLS\s+FIRST|NULLS\s+LAST)\b/gi, ' ')
          .trim();
        if (/^[a-z_]\w*$/i.test(item) && outputs.has(item.toLowerCase()))
          fail(
            name,
            `${rel(f)}:${lineOf(m.index)}  sorts by \`${item}\`, a ::text output column`,
            'qualify the sort column (`users.id`) so the sort uses its index (ENG-600)',
          );
      }
    }
    for (const m of text.matchAll(TEXT_ANY))
      fail(
        name,
        `${rel(f)}:${lineOf(m.index)}  ${m[0]}`,
        'bind a typed array (`col = ANY($1::uuid[])`, oxb_kernel_db::uuids) so the index serves it (ENG-600)',
      );
  }
}

// ---- Rule: table ownership (ENG-567, ENG-581, ENG-129) ---------------------------------------

// Known breaches, each one a follow-up that removes its line (the check fails on any other).
// None stands: ledger, wallet and faucet read the asset registry through the assets reader
// (OXB-14.20, OXB-14.37).
const TABLE_EXCEPTIONS = new Set([]);
const CREATE_TABLE = /CREATE TABLE (?:IF NOT EXISTS )?(?:"?public"?\.)?"?(\w+)"?\s*\(/gi;
const PARTITION_OF = /CREATE TABLE (?:IF NOT EXISTS )?(?:"?public"?\.)?"?\w+"?\s+PARTITION OF/i;
const TABLE_USE =
  /\b(?:FROM|JOIN|INTO|UPDATE|TRUNCATE(?:\s+TABLE)?|REFERENCES)\s+(?:ONLY\s+)?(?:"?public"?\.)?"?([a-z_]\w*)\b/gi;

const migrationsDir = join(root, 'migrations');
if (existsSync(migrationsDir)) {
  const tables = new Set();
  for (const f of list(migrationsDir)
    .filter((n) => n.endsWith('.sql'))
    .sort()) {
    for (const m of readFileSync(join(migrationsDir, f), 'utf8').matchAll(CREATE_TABLE)) {
      if (
        !PARTITION_OF.test(
          m[0] + readFileSync(join(migrationsDir, f), 'utf8').slice(m.index + m[0].length - 1, m.index + 120),
        )
      )
        tables.add(m[1]);
    }
  }
  for (const t of [...tables].sort()) {
    if (!ownerOf(t))
      fail('migrations', `table ${t} has no owner`, 'list it under its module in TABLE_OWNERS (ENG-567)');
  }
  for (const [name, c] of crates) {
    if (c.kind !== 'module') continue;
    for (const f of rsFiles(join(c.dir, 'src'))) {
      if (/(^|\/)(testing|tests?)(\.rs|\/)/.test(posixPath(rel(f)))) continue;
      // Test code after `#[cfg(test)]` and comment lines are not queries.
      const text = code(f)
        .map(([, l]) => l)
        .join('\n')
        .split('#[cfg(test)]')[0];
      const seen = new Set();
      for (const m of text.matchAll(TABLE_USE)) {
        const t = m[1];
        if (!tables.has(t) || seen.has(t)) continue;
        seen.add(t);
        const owner = ownerOf(t);
        if (owner && owner !== c.folder && !TABLE_EXCEPTIONS.has(`${name}:${t}`))
          fail(
            name,
            `${rel(f)} queries table ${t}, owned by ${owner}`,
            `a module reads another module's table through its *_port and a consumer trait, never its sqlx (ENG-567, ENG-583)`,
          );
      }
    }
  }
  // crates/app is wiring only (ENG-580): its adapters map types and forward to a provider's `app`
  // functions, so its src/ names no migrated table at all (ENG-567, ENG-583).
  for (const [name, c] of crates) {
    if (c.kind !== 'app') continue;
    for (const f of rsFiles(join(c.dir, 'src'))) {
      const lines = code(f);
      const text = lines
        .map(([, l]) => l)
        .join('\n')
        .split('#[cfg(test)]')[0];
      const lineOf = (i) => lines[text.slice(0, i).split('\n').length - 1]?.[0] ?? 0;
      const seen = new Set();
      for (const m of text.matchAll(TABLE_USE)) {
        const t = m[1];
        if (!tables.has(t) || seen.has(t)) continue;
        seen.add(t);
        fail(
          name,
          `${rel(f)}:${lineOf(m.index)} queries table ${t}, owned by ${ownerOf(t) ?? 'no module'}`,
          'an oxb_app adapter forwards to the owning module and runs no SQL of its own (ENG-567, ENG-583)',
        );
      }
    }
  }
}

// ---- Rule: oxb_app never reaches a module's infra (ENG-580, ENG-583) -------------------------

// An adapter forwards to the provider's `app` functions; `oxb_mod_<m>::infra` in crates/app/src
// is a provider's repository used from the wiring.
const MODULE_INFRA = /\boxb_mod_\w+::infra\b/g;
for (const [name, c] of crates) {
  if (c.kind !== 'app') continue;
  for (const f of rsFiles(join(c.dir, 'src'))) {
    for (const [n, l] of code(f)) {
      for (const m of l.matchAll(MODULE_INFRA))
        fail(
          name,
          `${rel(f)}:${n}  ${m[0]}`,
          "an oxb_app adapter calls the provider's `app` layer, never its `infra` (ENG-580, ENG-583)",
        );
    }
  }
}

// ---- Report -----------------------------------------------------------------------------------

if (errors.length) {
  console.error(`check:structure: ${errors.length} violation(s)\n`);
  for (const e of errors) console.error(`  ${e.crate}\n    ${e.what}\n    rule: ${e.rule}\n`);
  process.exit(1);
}
console.log(`check:structure: ok (${crates.size} crates)`);
