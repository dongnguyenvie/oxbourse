#!/usr/bin/env node
/**
 * Web structure gate (page -> view -> feature architecture). Checks the target layout
 * `apps/web/app/` (srcDir) plus `apps/web/server/`:
 *
 * R1  every `app/pages/<X>.vue` has `app/views/<X>/view.vue`; a page imports only `#imports`, `#app`,
 *     `vue`, `ROUTES` (for `definePageMeta`) and its own view; a `view.vue` with no page is an orphan (see ORPHAN_VIEWS).
 * R2  a view folder (dir holding `view.vue`) imports no other view folder and no generated service
 *     (`~/core/api/__generated__/<app>/<tag>/<tag>`; types from `…/models` are fine): features call the API.
 * R4  outside `features/<x>/` only the barrel `~/features/<x>` may be imported (see ALLOW_DEEP); inside a
 *     feature use relative imports; a relative import never escapes into another feature.
 * R5  `shared/` and `core/` import no `features/`, `views/` or `shell/`; `features/` imports no `views/` or
 *     `shell/` (the layout parts that compose features);
 *     the feature import graph has no cycle.
 * R6  `nuxt.config.ts` sets `imports.autoImport: false` and `components.dirs: []`; every component tag in
 *     a `.vue` template has an import binding (or local registration) in that file's script; vue-i18n's
 *     global `<i18n-t>` is exempt like `$t`.
 *
 * Usage: node scripts/check-web-structure.mjs [--root <dir>]   (default root: apps/web; exits 1 on any violation)
 */
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

/** Views that deliberately have no page of their own (path of the view folder under `views/`). */
const ORPHAN_VIEWS = new Set([]);
/** Deep imports allowed anywhere, as paths under `app/` without extension (R4). */
const ALLOW_DEEP = new Set(['features/admin/ag-grid', 'features/admin/components/data-grid.vue']);
/**
 * `server/**` (Nitro) may import any `.ts` file of a feature directly: a barrel also re-exports
 * `.vue` components, which the Nitro bundle does not compile (R4).
 */
const SERVER_DEEP = /\.ts$|^[^.]+$/;
/** Specifiers a page may import besides its view (R1). */
const PAGE_ALLOWED = new Set(['#imports', '#app', 'vue', '~/core/navigation/routes']);
/** Vue built-ins that need no import (R6), compared as lowercase without dashes. */
const BUILT_INS = new Set(
  [
    'component',
    'transition',
    'transition-group',
    'keep-alive',
    'slot',
    'template',
    'teleport',
    'suspense',
    // vue-i18n registers it globally, like `$t`
    'i18n-t',
  ].map((n) => n.replace(/-/g, '')),
);
const SKIP_DIRS = new Set(['__generated__', '.nuxt', '.output', 'node_modules', '.data', '.nitro', '.cache']);

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const rootArg = args.indexOf('--root');
const ROOT = rootArg >= 0 && args[rootArg + 1] ? resolve(args[rootArg + 1]) : join(REPO_ROOT, 'apps/web');
const APP = join(ROOT, 'app');
const SERVER = join(ROOT, 'server');
const posix = (p) => p.split(sep).join('/');

if (!existsSync(APP)) {
  console.log(
    `check:web-structure: ${posix(relative(process.cwd(), APP)) || APP} not found (app/ layout not in place yet), skipping`,
  );
  process.exit(0);
}

const problems = [];
const report = (rel, rule, message) => problems.push({ rel, rule, message });

function* walk(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (!SKIP_DIRS.has(entry.name)) yield* walk(join(dir, entry.name));
    } else yield join(dir, entry.name);
  }
}

/** Compiler for template parsing: resolvable from the web package, the repo root or pnpm's store. */
function loadCompiler() {
  const bases = [join(ROOT, 'package.json'), join(REPO_ROOT, 'package.json')];
  const store = join(REPO_ROOT, 'node_modules/.pnpm');
  if (existsSync(store)) {
    for (const d of readdirSync(store))
      if (d.startsWith('@vue+compiler-sfc@'))
        bases.push(join(store, d, 'node_modules/@vue/compiler-sfc/package.json'));
  }
  for (const base of bases) {
    try {
      return createRequire(base)('@vue/compiler-sfc');
    } catch {
      // not resolvable from this base; try the next
    }
  }
  return null;
}
const compiler = loadCompiler();

const stripComments = (text) =>
  text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[\s;{}(),])\/\/[^\n]*/g, '$1');

/** Script text of a file: the file itself for `.ts`, the `<script>` blocks for `.vue`. */
function scriptOf(rel, text) {
  if (!rel.endsWith('.vue')) return text;
  return [...text.matchAll(/<script\b[^>]*>([\s\S]*?)<\/script>/g)].map((m) => m[1]).join('\n');
}

/** Static `import/export … from`, side-effect `import 'x'` and `import('x')`. Returns { spec, clause }. */
function importsOf(script) {
  const code = stripComments(script);
  const found = [];
  for (const m of code.matchAll(/\b(?:import|export)\b([\w\s,{}*$]*?)\bfrom\s*['"]([^'"\n]+)['"]/g))
    found.push({ spec: m[2], clause: m[1] });
  for (const m of code.matchAll(/\bimport\s*['"]([^'"\n]+)['"]/g)) found.push({ spec: m[1], clause: '' });
  for (const m of code.matchAll(/\bimport\s*\(\s*['"]([^'"\n]+)['"]\s*\)/g))
    found.push({ spec: m[1], clause: '' });
  return found;
}

/** Local names an import clause binds. */
function bindingsOfClause(clause) {
  const names = [];
  const braces = /\{([^}]*)\}/.exec(clause);
  if (braces) {
    for (const part of braces[1].split(',')) {
      const p = part.trim().replace(/^type\s+/, '');
      if (!p) continue;
      names.push(
        p
          .split(/\s+as\s+/)
          .pop()
          .trim(),
      );
    }
  }
  const rest = clause.replace(/\{[^}]*\}/, '').replace(/^\s*type\s+/, '');
  const ns = /\*\s*as\s+([\w$]+)/.exec(rest);
  if (ns) names.push(ns[1]);
  const def = /^[\s,]*([\w$]+)[\s,]*$/.exec(rest.replace(/\*\s*as\s+[\w$]+/, ''));
  if (def) names.push(def[1]);
  return names;
}

/** Resolve a specifier to a path under `app/` (posix, no leading slash), or null when external. */
function resolveSpec(spec, fromAbs) {
  let abs;
  if (/^(~|@)\//.test(spec)) abs = join(APP, spec.slice(2));
  else if (/^(~~|@@)\//.test(spec)) abs = join(ROOT, spec.slice(3));
  else if (spec.startsWith('./') || spec.startsWith('../')) abs = resolve(dirname(fromAbs), spec);
  else return null;
  const rel = posix(relative(APP, abs));
  return rel;
}
const isAlias = (spec) => /^(~|@)\//.test(spec);
const stripExt = (p) => p.replace(/\.(ts|js|mjs|mts)$/, '');
const noIndex = (p) => stripExt(p).replace(/\/index$/, '');

// ---- collect files -------------------------------------------------------------------------------------------
const rootRel = (abs) => posix(relative(ROOT, abs));
const appFiles = [...walk(APP)]
  .filter((p) => /\.(ts|vue|mts|js|mjs)$/.test(p))
  .map((abs) => ({
    abs,
    rel: posix(relative(APP, abs)),
    shown: rootRel(abs),
    text: readFileSync(abs, 'utf8'),
  }));
const serverFiles = existsSync(SERVER)
  ? [...walk(SERVER)]
      .filter((p) => /\.(ts|mts|js|mjs)$/.test(p))
      .map((abs) => ({ abs, rel: null, shown: rootRel(abs), text: readFileSync(abs, 'utf8') }))
  : [];
for (const f of [...appFiles, ...serverFiles]) {
  f.imports = importsOf(scriptOf(f.shown, f.text)).map((i) => ({ ...i, to: resolveSpec(i.spec, f.abs) }));
}
const appSet = new Set(appFiles.map((f) => f.rel));

// ---- R1: pages and views ---------------------------------------------------------------------------------------
const pages = appFiles.filter((f) => /^pages\/.+\.vue$/.test(f.rel));
const views = appFiles.filter((f) => /^views\/(.+\/)?view\.vue$/.test(f.rel));
for (const page of pages) {
  const x = page.rel.slice('pages/'.length, -'.vue'.length);
  const viewRel = `views/${x}/view.vue`;
  if (!appSet.has(viewRel)) report(page.shown, 'R1', `missing view app/${viewRel}`);
  for (const i of page.imports) {
    if (PAGE_ALLOWED.has(i.spec)) continue;
    if (i.to !== null && i.to === viewRel) continue;
    report(page.shown, 'R1', `imports '${i.spec}'; a page imports only #imports, #app, vue and ~/${viewRel}`);
  }
}
const pageDirs = new Set(pages.map((p) => p.rel.slice('pages/'.length, -'.vue'.length)));
for (const view of views) {
  const x = view.rel.slice('views/'.length, -'/view.vue'.length);
  if (view.rel === 'views/view.vue') continue;
  if (!pageDirs.has(x) && !ORPHAN_VIEWS.has(x))
    report(view.shown, 'R1', `no page app/pages/${x}.vue for this view`);
}

// ---- R2 (ENG-461): view folders --------------------------------------------------------------------------------------------
const viewDirs = new Set(views.map((v) => dirname(v.rel)));
/** Nearest ancestor directory (self included) of a path under `views/` that holds a `view.vue`. */
function viewFolder(p) {
  let d = p.startsWith('views/') ? dirname(p) : null;
  const probe = p.replace(/\/$/, '');
  if (!d) return null;
  // a specifier may name a directory (`~/views/b`): try it first
  for (let cur = viewDirs.has(probe) ? probe : d; cur && cur !== '.' && cur !== 'views'; cur = dirname(cur)) {
    if (viewDirs.has(cur)) return cur;
  }
  return null;
}
for (const f of appFiles.filter((a) => a.rel.startsWith('views/'))) {
  const own = viewFolder(f.rel);
  for (const i of f.imports) {
    if (i.to !== null && own) {
      const other = viewFolder(i.to);
      if (other && other !== own)
        report(
          f.shown,
          'R2',
          `imports another view '${i.spec}' (app/${other}); move shared parts to a feature or shared`,
        );
    }
    if (i.to !== null && /^core\/api\/__generated__\/[^/]+\/([^/]+)\/\1$/.test(i.to))
      report(
        f.shown,
        'R2',
        `imports the generated service '${i.spec}'; views call the API through a feature`,
      );
  }
}

// ---- R4 / R5: features, layers -------------------------------------------------------------------------------------
const featureOf = (rel) => (rel && /^features\/[^/]+\//.test(rel) ? rel.split('/')[1] : null);
const edges = new Map(); // "x->y" -> { from, to, file, spec }
const consumers = [...appFiles, ...serverFiles];
for (const f of consumers) {
  const inServer = f.rel === null;
  const fx = featureOf(f.rel);
  const topDir = f.rel ? f.rel.split('/')[0] : null;
  for (const i of f.imports) {
    const r = i.to;
    if (r === null) continue;
    if (r.startsWith('features/')) {
      const y = r.split('/')[1];
      const deep = noIndex(r) !== `features/${y}`;
      if (fx && y === fx) {
        if (isAlias(i.spec))
          report(f.shown, 'R4', `imports '${i.spec}' from inside its own feature; use a relative import`);
      } else {
        if (fx && !isAlias(i.spec))
          report(
            f.shown,
            'R4',
            `relative import '${i.spec}' escapes into feature '${y}'; use ~/features/${y}`,
          );
        else if (deep) {
          const allowed = ALLOW_DEEP.has(stripExt(r)) || (inServer && SERVER_DEEP.test(r));
          if (!allowed)
            report(
              f.shown,
              'R4',
              `deep import '${i.spec}'; import the barrel ~/features/${y} (or add to ALLOW_DEEP)`,
            );
        }
        if (fx && fx !== y) {
          const key = `${fx}->${y}`;
          if (!edges.has(key)) edges.set(key, { from: fx, to: y, file: f.shown, spec: i.spec });
        }
      }
    }
    if (
      (topDir === 'shared' || topDir === 'core') &&
      (r.startsWith('features/') || r.startsWith('views/') || r.startsWith('shell/'))
    )
      report(
        f.shown,
        'R5',
        `${topDir}/ imports '${i.spec}'; shared and core import no features, views or shell`,
      );
    if (topDir === 'features' && (r.startsWith('views/') || r.startsWith('shell/')))
      report(f.shown, 'R5', `feature imports '${i.spec}'; features import no views or shell`);
  }
}

// Tarjan SCC over the feature graph.
{
  const adj = new Map();
  for (const { from, to } of edges.values()) {
    if (!adj.has(from)) adj.set(from, []);
    adj.get(from).push(to);
    if (!adj.has(to)) adj.set(to, []);
  }
  let index = 0;
  const idx = new Map();
  const low = new Map();
  const onStack = new Set();
  const stack = [];
  const sccs = [];
  const strong = (v) => {
    idx.set(v, index);
    low.set(v, index++);
    stack.push(v);
    onStack.add(v);
    for (const w of adj.get(v)) {
      if (!idx.has(w)) {
        strong(w);
        low.set(v, Math.min(low.get(v), low.get(w)));
      } else if (onStack.has(w)) low.set(v, Math.min(low.get(v), idx.get(w)));
    }
    if (low.get(v) === idx.get(v)) {
      const comp = [];
      let w;
      do {
        w = stack.pop();
        onStack.delete(w);
        comp.push(w);
      } while (w !== v);
      if (comp.length > 1) sccs.push(comp.sort());
    }
  };
  for (const v of [...adj.keys()].sort()) if (!idx.has(v)) strong(v);
  for (const comp of sccs) {
    const inComp = new Set(comp);
    const parts = [...edges.values()]
      .filter((e) => inComp.has(e.from) && inComp.has(e.to))
      .sort((a, b) => `${a.from}${a.to}`.localeCompare(`${b.from}${b.to}`))
      .map((e) => `${e.from} -> ${e.to} (${e.file} imports '${e.spec}')`);
    report('app/features', 'R5', `import cycle between features ${comp.join(', ')}: ${parts.join('; ')}`);
  }
}

// ---- R6: explicit imports ---------------------------------------------------------------------------------------------
{
  const cfgPath = join(ROOT, 'nuxt.config.ts');
  if (!existsSync(cfgPath)) report('nuxt.config.ts', 'R6', 'file not found');
  else {
    const cfg = stripComments(readFileSync(cfgPath, 'utf8'));
    if (!/\bimports\s*:\s*\{[^}]*\bautoImport\s*:\s*false\b/s.test(cfg))
      report('nuxt.config.ts', 'R6', 'imports.autoImport must be false');
    if (!/\bcomponents\s*:\s*(\{[^}]*\bdirs\s*:\s*\[\s*\]|\[\s*\])/s.test(cfg))
      report('nuxt.config.ts', 'R6', 'components.dirs must be []');
  }
}

const camel = (s) => s.replace(/-(\w)/g, (_, c) => c.toUpperCase());
const pascal = (s) => camel(s).replace(/^\w/, (c) => c.toUpperCase());

function templateTags(text) {
  if (compiler) {
    const { descriptor, errors } = compiler.parse(text, { sourceMap: false });
    if (!errors.length) {
      const tags = new Set();
      const visit = (node) => {
        if (node.type === 1) {
          if (node.tagType === 1) tags.add(node.tag);
          // `v-pre` subtrees are raw text
          if (node.props?.some((p) => p.name === 'pre')) return;
        }
        for (const c of node.children ?? []) if (typeof c === 'object') visit(c);
      };
      if (descriptor.template?.ast) visit(descriptor.template.ast);
      return tags;
    }
  }
  // Fallback: PascalCase or hyphenated tags in the <template> block.
  const tpl =
    /<template\b[^>]*>([\s\S]*)<\/template>\s*(?:<(?:script|style)\b|$)/.exec(text) ??
    /<template\b[^>]*>([\s\S]*)<\/template>/.exec(text);
  const tags = new Set();
  if (!tpl) return tags;
  for (const m of tpl[1]
    .replace(/<!--[\s\S]*?-->/g, '')
    .matchAll(/<([A-Z][\w.]*|[a-z][\w]*-[\w-]+)(?=[\s/>])/g))
    tags.add(m[1]);
  return tags;
}

for (const f of appFiles.filter((a) => a.rel.endsWith('.vue'))) {
  const script = scriptOf(f.rel, f.text);
  const code = stripComments(script);
  const bound = new Set();
  for (const i of importsOf(script)) for (const n of bindingsOfClause(i.clause)) bound.add(n);
  for (const m of code.matchAll(/\bimport\s+([\w$]+)\s+from\s*['"]/g)) bound.add(m[1]);
  for (const m of code.matchAll(/\b(?:const|let|var|function|class)\s+([\w$]+)/g)) bound.add(m[1]);
  const reg = /\bcomponents\s*:\s*\{([^}]*)\}/.exec(code);
  if (reg)
    for (const part of reg[1].split(','))
      bound.add(
        part
          .split(':')[0]
          .trim()
          .replace(/^['"]|['"]$/g, ''),
      );
  for (const tag of templateTags(f.text)) {
    const root = tag.split('.')[0];
    if (BUILT_INS.has(root.replace(/-/g, '').toLowerCase())) continue;
    if (bound.has(root) || bound.has(camel(root)) || bound.has(pascal(root))) continue;
    report(f.shown, 'R6', `<${tag}> has no import in the script; import it explicitly`);
  }
}

// ---- output ---------------------------------------------------------------------------------------------------------------
const scanned = appFiles.length + serverFiles.length;
if (problems.length) {
  const byRule = new Map();
  for (const p of problems) byRule.set(p.rule, [...(byRule.get(p.rule) ?? []), p]);
  const lines = [];
  for (const rule of [...byRule.keys()].sort()) {
    const list = byRule.get(rule);
    lines.push(`${rule} (${list.length})`);
    for (const p of list.sort((a, b) => a.rel.localeCompare(b.rel)))
      lines.push(`  ${p.rel}: ${p.message} (${rule})`);
  }
  console.error(`check:web-structure: ${problems.length} problem(s)\n${lines.join('\n')}`);
  process.exit(1);
}
console.log(
  `check:web-structure: ${scanned} files, ${pages.length} pages, ${views.length} views OK` +
    (compiler ? '' : ' (no @vue/compiler-sfc: template tags matched by regex)'),
);
