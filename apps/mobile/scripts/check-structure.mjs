#!/usr/bin/env node
/**
 * Mobile structure gate (engineering.md "Mobile structure"): fails on a rule marked *checked* there.
 * Run with `pnpm --filter mobile check:structure`; part of `pnpm typecheck:all`.
 */
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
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
  text: readFileSync(path, 'utf8'),
}));

const problems = [];
const report = (rel, rule, message) => problems.push(`${rel}: ${message} (${rule})`);
const imports = (text) =>
  [...text.matchAll(/^(?:import|export)\s[^;]*?from\s+'([^']+)'/gms)].map((m) => m[1]);

const kebab = (name) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, '$1-$2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1-$2')
    .toLowerCase();
const exported = (text) =>
  [...text.matchAll(/^export (?:default )?(?:async )?(?:function|const|class) ([A-Za-z_$][\w$]*)/gm)].map(
    (m) => m[1],
  );
/** Headless components that bridge the API to a store (ENG-370): they may call the generated API. */
const BRIDGES =
  /-events\.tsx$|\/purchase-sync\.tsx$|\/push-setup\.tsx$|\/app-status-gate\.tsx$|\/notifications\/push\.ts$/;
/** A `.tsx` that renders no UI of its own sits at its feature's root, next to the bridges. */
const HEADLESS = /\/voice-player-host\.tsx$/;
/** A context file holds its provider and its `useX` (ENG-392). */
const CONTEXTS = new Set(['src/shared/components/toast.tsx', 'src/shared/components/confirm-dialog.tsx']);
/** Files of sibling variants, named after the family (ENG-392). */
const FAMILIES = new Set([]);

/** A route file may import only these (ENG-490); a feature only through its barrel. */
const ROUTE_IMPORTS = /^(expo-router|@repo\/core|@\/core\/navigation\/routes|@\/features\/[^/]+)$/;
/** Lines a route file may have (ENG-490): params, a guard and one screen fit in less. */
const ROUTE_LINES = 15;
/** The folder a feature file's role puts it in (ENG-392, ENG-492): '' is the feature root. */
function roleFolder(rel, name) {
  if (/-screen\.tsx$/.test(rel)) return 'screens';
  if (/^use-/.test(name)) return 'hooks';
  if (rel.endsWith('.tsx') && !BRIDGES.test(rel) && !HEADLESS.test(rel)) return 'components';
  return '';
}
/** Feature graph for ENG-498: feature -> features its files import. */
const featureEdges = new Map();

for (const { rel, text } of files) {
  const name = rel
    .split('/')
    .pop()
    .replace(/\.(ts|tsx)$/, '');
  const from = imports(text);
  const inApp = rel.startsWith('app/');

  // ENG-490: a route reads its params and renders one feature screen; layouts and `+` files are wiring.
  if (inApp && !/(^|\/)(_layout|\+[^/]+)\.tsx$/.test(rel)) {
    const lines = text.trimEnd().split('\n').length;
    if (lines > ROUTE_LINES) report(rel, 'ENG-490', `${lines} lines; a route has at most ${ROUTE_LINES}`);
    for (const f of from)
      if (!ROUTE_IMPORTS.test(f))
        report(
          rel,
          'ENG-490',
          `imports ${f}; a route imports expo-router, @repo/core, @/core/navigation/routes and feature barrels`,
        );
    for (const m of text.matchAll(/\b(use[A-Z]\w*)\(/g))
      if (m[1] !== 'useLocalSearchParams') report(rel, 'ENG-490', `calls ${m[1]}; move it into the screen`);
    const reexport = /^export \{ (\w+Screen) as default \} from '@\/features\/[^/']+';$/m.exec(text);
    const tags = new Set(
      [...text.matchAll(/(?<![\w)\]])<([A-Z][\w.]*)/g)].map((m) => m[1]).filter((n) => n !== 'Redirect'),
    );
    const rendered = [...tags];
    if (!reexport && (rendered.length !== 1 || !/Screen$/.test(rendered[0])))
      report(
        rel,
        'ENG-490',
        `renders ${rendered.join(', ') || 'nothing'}; a route renders one <XScreen> from a feature barrel (or a <Redirect>)`,
      );
  }

  // ENG-491: route params are read in app/ and passed to the screen as props.
  if (!inApp && /\buseLocalSearchParams\b/.test(text))
    report(rel, 'ENG-491', 'reads useLocalSearchParams; the route reads params and passes them as props');

  // ENG-376, ENG-392, ENG-492: a feature file sits in the folder of its role; screens/, components/ and
  // hooks/ have no subfolders, and a feature has no other folder but i18n/.
  const place = /^src\/features\/[^/]+\/(?:([^/]+)\/)?([^/]+)$/.exec(rel);
  if (rel.startsWith('src/features/') && !rel.includes('/i18n/')) {
    const folder = place?.[1] ?? '';
    const want = place && roleFolder(rel, name);
    if (!place || !['', 'screens', 'components', 'hooks'].includes(folder))
      report(rel, 'ENG-392', 'a feature holds screens/, components/, hooks/ and i18n/, without subfolders');
    else if (folder !== want)
      report(
        rel,
        'ENG-392',
        `belongs in ${want ? `${want}/` : 'the feature root'}; screens/ holds *-screen.tsx, hooks/ use-*.ts(x), components/ the other UI .tsx`,
      );
  }

  // ENG-498: collect the feature graph; cycles are reported after the loop.
  const own = /^src\/features\/([^/]+)\//.exec(rel)?.[1];
  if (own)
    for (const f of from) {
      const other = /^@\/features\/([^/]+)/.exec(f)?.[1];
      if (other && other !== own) {
        if (!featureEdges.has(own)) featureEdges.set(own, new Map());
        if (!featureEdges.get(own).has(other)) featureEdges.get(own).set(other, rel);
      }
    }

  // ENG-374: colour values only in src/shared/theme/colors.ts.
  if (rel !== 'src/shared/theme/colors.ts') {
    const colour = /#[0-9A-Fa-f]{3,8}\b|\brgba?\(|color=["'](?:white|black)["']/.exec(
      text.replace(/^\s*(\/\/|\*).*$/gm, ''),
    );
    if (colour) report(rel, 'ENG-374', `colour literal ${colour[0]}; use src/shared/theme/colors.ts`);
  }

  // ENG-390: core and shared never import a feature.
  if (rel.startsWith('src/core/') || rel.startsWith('src/shared/')) {
    for (const f of from) if (f.startsWith('@/features')) report(rel, 'ENG-390', `imports ${f}`);
  }

  // ENG-370: the generated API services and hooks only in hooks, stores, bridges and core; screens
  // and components read and write through a use-*.ts hook (the generated hooks are ENG-371's reads).
  if (/from '@\/core\/api\/__generated__\//.test(text)) {
    const allowed =
      rel.startsWith('src/core/') ||
      /\/use-[^/]+\.tsx?$/.test(rel) ||
      /-store\.ts$/.test(rel) ||
      BRIDGES.test(rel);
    if (!allowed) report(rel, 'ENG-370', 'imports a generated API module; use a use-*.ts hook');
  }
  // ENG-371: mutations are generated service calls wrapped in `attempt` (a Result), never useMutation.
  if (/\buseMutation\b/.test(text))
    report(rel, 'ENG-371', 'useMutation; call the generated service through attempt() with usePending');

  // ENG-378: another feature only through its barrel; src/i18n merges each feature's messages (ENG-494).
  for (const f of from) {
    const deep = /^@\/features\/([^/]+)\/./.exec(f);
    const messages = rel.startsWith('src/i18n/') && /^@\/features\/[^/]+\/i18n\/(en|vi)$/.test(f);
    if (deep && !messages && !rel.startsWith(`src/features/${deep[1]}/`))
      report(rel, 'ENG-378', `imports ${f}; use @/features/${deep[1]}`);
  }

  // ENG-493: a message file holds messages only; nothing but src/i18n reads it.
  if (
    /^src\/(features\/[^/]+\/)?i18n\/(shell\/)?(en|vi)\.ts$/.test(rel) &&
    !rel.startsWith('src/i18n/en') &&
    !rel.startsWith('src/i18n/vi')
  )
    for (const f of from)
      if (f !== './en') report(rel, 'ENG-493', `imports ${f}; a message file imports only the type of ./en`);
  if (!rel.startsWith('src/i18n/'))
    for (const f of from)
      if (/\/i18n\/(en|vi)$/.test(f)) report(rel, 'ENG-493', `imports ${f}; read messages through t()`);

  // ENG-497: the brand (name, link scheme, storage-key prefix) is written only in src/core/brand.ts and messages.
  if (rel !== 'src/core/brand.ts' && !/^src\/(features\/[^/]+\/)?i18n\//.test(rel)) {
    const brand = /heart[ -]?flint|['"`]hf\./i.exec(text.replace(/^\s*(\/\/|\/\*|\*).*$/gm, ''));
    if (brand) report(rel, 'ENG-497', `brand value ${brand[0]}; use src/core/brand.ts`);
  }

  // ENG-392: hook files are named after their hook, hooks live in hook, store or context files.
  const hooks = exported(text).filter((n) => /^use[A-Z]/.test(n));
  if (/^use-/.test(name)) {
    if (hooks.length !== 1 || kebab(hooks[0]) !== name)
      report(
        rel,
        'ENG-392',
        `exports ${hooks.join(', ') || 'no hook'}; a use-<name> file exports use<Name> only`,
      );
  } else if (hooks.length && !/-store$/.test(name) && !CONTEXTS.has(rel) && !inApp) {
    report(rel, 'ENG-392', `exports ${hooks.join(', ')} outside a use-*.ts / *-store.ts file`);
  }

  // ENG-375: module state in a store file.
  if (/\bcreateStore\(/.test(text) && !/-store$/.test(name) && rel !== 'src/core/store.ts')
    report(rel, 'ENG-375', 'createStore outside a *-store.ts file');

  // ENG-392: a component file is named after its main export.
  if (rel.endsWith('.tsx') && !inApp && !/^use-/.test(name) && !CONTEXTS.has(rel) && !FAMILIES.has(rel)) {
    const components = exported(text).filter((n) => /^[A-Z]/.test(n));
    if (components.length && !components.some((n) => kebab(n) === name))
      report(rel, 'ENG-392', `exports ${components.join(', ')}; name the file after its main component`);
  }
}

// ENG-498: features import each other one way; a cycle names the files that close it.
const done = new Set();
const cycles = new Set();
function visit(feature, path) {
  if (path.includes(feature)) {
    const loop = [...path.slice(path.indexOf(feature)), feature];
    const via = loop.slice(0, -1).map((f, i) => featureEdges.get(f).get(loop[i + 1]));
    const key = [...loop.slice(1)].sort().join();
    if (cycles.has(key)) return;
    cycles.add(key);
    report(via[0], 'ENG-498', `feature cycle ${loop.join(' -> ')} (via ${via.join(', ')})`);
    return;
  }
  if (done.has(feature)) return;
  for (const next of featureEdges.get(feature)?.keys() ?? []) visit(next, [...path, feature]);
  done.add(feature);
}
for (const feature of featureEdges.keys()) visit(feature, []);

if (problems.length) {
  console.error(
    `check:structure: ${problems.length} problem(s)\n${problems.map((p) => `  ${p}`).join('\n')}`,
  );
  process.exit(1);
}
console.log(`check:structure: ${files.length} files OK`);
