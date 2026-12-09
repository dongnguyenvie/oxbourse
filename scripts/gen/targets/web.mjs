/**
 * Web targets (docs/web-architecture.md, ENG-380..386, ENG-460). Paths are under
 * `apps/web`: pages → views → features → shared → core, every file imports what it uses.
 */
import { readOperation } from '../lib/openapi-op.mjs';
import { addJsonKeys, appendLine, insertInBlock, viPlaceholder } from '../lib/edit.mjs';
import { GenError, KEBAB, assertName, camel, capitalize, pascal } from '../lib/names.mjs';

const WEB = 'apps/web';
const APP = `${WEB}/app`;
const ROUTES_FILE = `${APP}/core/navigation/routes.ts`;
const NUXT_CONFIG = `${WEB}/nuxt.config.ts`;
const LOCALES = `${WEB}/i18n/locales`;
/** Routes whose first segment is session-only: they need `false` under `i18n.pages`. */
const UNPREFIXED_ROOTS = new Set(['app', 'admin', 'sign-in', 'onboarding']);
/** ROUTES group for a route's first segment; everything else is `public`. */
const ROUTE_GROUPS = { app: 'app', admin: 'admin', 'sign-in': 'auth', onboarding: 'onboarding' };

// ---------------------------------------------------------------- feature

export function webFeature(plan, [name]) {
  assertName('feature name', name, KEBAB, 'promo-banner');
  const dir = `${APP}/features/${name}`;
  const typeName = `${pascal(name)}Placeholder`;
  plan.create(
    `${dir}/index.ts`,
    `/**
 * Public API of the "${name}" feature (R4, ENG-458): the only entry point for code outside
 * this folder. Import from '~/features/${name}', never from a file inside it. Add an export when
 * another feature, a view or a layout needs it.
 *
 * Do not re-export side-effect, heavy or server-only files (plugins, ag-grid
 * registration, anything that touches \`process.server\`): import those by path
 * where they are needed, so the barrel stays cheap and cycle-free.
 */
export type { ${typeName} } from './${name}-types';
`,
  );
  plan.create(
    `${dir}/${name}-types.ts`,
    `/** Placeholder: replace with the real ${name} types. */\nexport type ${typeName} = Record<string, never>;\n`,
  );
}

// ------------------------------------------------------------------- page

function parseRoute(raw) {
  const route = (raw ?? '').replace(/\.vue$/, '').replace(/^\/+|\/+$/g, '');
  if (!route) throw new GenError('route is empty');
  const segments = route.split('/');
  const params = [];
  for (const seg of segments) {
    if (/[[\]]/.test(seg)) {
      const m = seg.match(/^\[([A-Za-z_]\w*)\]$/);
      if (!m) throw new GenError(`unsupported segment "${seg}": only plain [param] segments are supported`);
      params.push(m[1]);
    } else if (!KEBAB.test(seg)) throw new GenError(`segment "${seg}" must be kebab-case`);
  }
  return { route, segments, params };
}

const urlOf = (segments) => {
  const parts = segments.map((s) => (s.startsWith('[') ? '${' + s.slice(1, -1) + '}' : s));
  if (parts.at(-1) === 'index') parts.pop();
  return '/' + parts.join('/');
};

function pageSource({ route, params }, layout, title) {
  const imports = [];
  if (layout) imports.push('definePageMeta');
  if (params.length) imports.push('useRoute');
  const lines = ['<script setup lang="ts">'];
  if (imports.length) lines.push(`import { ${imports.join(', ')} } from '#imports';`);
  lines.push(`import View from '~/views/${route}/view.vue';`, '', `/** ${title} (TODO: spec reference). */`);
  if (layout) lines.push(`definePageMeta({ layout: '${layout}' });`);
  if (params.length) lines.push('const route = useRoute();');
  lines.push('</script>', '', '<template>');
  const props = params.map((p) => ` :${p}="String(route.params.${p})"`).join('');
  lines.push(`  <View${props} />`, '</template>', '');
  return lines.join('\n');
}

function viewSource({ params }, feature, titleKey) {
  const lines = ['<script setup lang="ts">', "import { useHead, useI18n } from '#imports';"];
  if (feature) lines.push(`// import { … } from '~/features/${feature}';`);
  lines.push('');
  if (params.length) lines.push(`defineProps<{ ${params.map((p) => `${p}: string`).join('; ')} }>();`);
  lines.push(
    'const { t } = useI18n();',
    '',
    `useHead({ title: () => t('${titleKey}') });`,
    '</script>',
    '',
    '<template>',
    '  <section />',
    '</template>',
    '',
  );
  return lines.join('\n');
}

/** i18n title key: `<segments camelCased>.title`, a trailing [param] reads as `detail`. */
function titleKeyOf({ segments }) {
  const parts = segments.filter((s) => s !== 'index').map((s) => (s.startsWith('[') ? 'detail' : camel(s)));
  if (!parts.length) parts.push('home');
  return [...parts, 'title'].join('.');
}

function addI18nPage(plan, route) {
  const hint = `add '${route}': false under i18n.pages in ${NUXT_CONFIG} yourself`;
  if (!plan.exists(NUXT_CONFIG)) return plan.warn(hint);
  plan.edit(NUXT_CONFIG, (text) => {
    const lines = text.split('\n');
    const start = lines.findIndex((l) => /^\s*pages:\s*\{\s*$/.test(l));
    if (start < 0) return (plan.warn(`no "pages: {" block; ${hint}`), text);
    const indent = lines[start].match(/^\s*/)[0];
    const end = lines.findIndex(
      (l, i) => i > start && /^\s*\},?\s*$/.test(l) && l.match(/^\s*/)[0] === indent,
    );
    if (end < 0) return (plan.warn(`could not find the end of i18n.pages; ${hint}`), text);
    const key = /^[A-Za-z_$][\w$]*$/.test(route) ? route : `'${route}'`;
    const block = lines.slice(start + 1, end);
    if (block.some((l) => l.includes(':') && l.trim().replace(/^['"]|['"]?:.*$/g, '') === route)) return text;
    lines.splice(end, 0, `${indent}  ${key}: false,`);
    return lines.join('\n');
  });
}

/** The ROUTES key and value of a parsed route (ENG-385). */
function routesEntry({ segments, params }) {
  const group = ROUTE_GROUPS[segments[0]] ?? 'public';
  const rest = segments.filter((s) => s !== 'index');
  const names = (group === 'public' ? rest : rest.slice(1)).filter((s) => !s.startsWith('['));
  let name = names.length
    ? names.map((s, i) => (i ? capitalize(camel(s)) : camel(s))).join('')
    : group === 'auth'
      ? 'signIn'
      : 'home';
  if (segments.length > 1 && segments.at(-1).startsWith('[') && params.length === 1) name += 'Detail';
  const path = urlOf(segments);
  // `page()` / `pageWith()` type the path against app/pages (ENG-385); `pageWith` takes one param.
  const value =
    params.length === 0
      ? `page('${path}')`
      : params.length === 1
        ? `pageWith('${path.replace(/\$\{(\w+)\}/g, ':$1()')}')`
        : `(${params.map((p) => `${p}: string`).join(', ')}) => \`${path}\``;
  return { group, name, path, value };
}

function addRoutesEntry(plan, { group, name, path, value }) {
  const snippet = `ROUTES.${group}: ${name}: ${value},`;
  if (!plan.exists(ROUTES_FILE)) return plan.warn(`${ROUTES_FILE} not found; add ${snippet}`);
  plan.edit(ROUTES_FILE, (text) => {
    const lines = text.split('\n');
    const start = lines.findIndex((l) => new RegExp(`^  ${group}: \\{\\s*$`).test(l));
    const end = start < 0 ? -1 : lines.findIndex((l, i) => i > start && /^ {2}\},?\s*$/.test(l));
    if (end < 0) return (plan.warn(`ROUTES.${group} not found in ${ROUTES_FILE}; add ${snippet}`), text);
    const block = lines.slice(start, end);
    if (
      block.some(
        (l) => l.trim().startsWith(`${name}:`) || l.includes(`'${path}'`) || l.includes(`\`${path}\``),
      )
    )
      return (plan.warn(`ROUTES.${group} already has ${name} or ${path}; not touched`), text);
    lines.splice(end, 0, `    ${name}: ${value},`);
    return lines.join('\n');
  });
}

export function webPage(plan, [rawRoute], flags) {
  if (!rawRoute)
    throw new GenError(
      'usage: pnpm gen web:page <route> [--layout <name>] [--feature <x>] [--title "English title"]',
    );
  const parsed = parseRoute(rawRoute);
  const { route, segments } = parsed;
  if (flags.feature) assertName('--feature', flags.feature, KEBAB, 'admin-users');
  const titleKey = titleKeyOf(parsed);
  const title =
    flags.title ??
    capitalize(
      segments
        .filter((s) => s !== 'index')
        .map((s) => (s.startsWith('[') ? 'detail' : s.replace(/-/g, ' ')))
        .join(' ') || 'Home',
    );
  plan.createNew(`${APP}/pages/${route}.vue`, pageSource(parsed, flags.layout, title));
  plan.create(`${APP}/views/${route}/view.vue`, viewSource(parsed, flags.feature, titleKey));
  if (UNPREFIXED_ROOTS.has(segments[0])) addI18nPage(plan, route);
  addJsonKeys(plan, `${LOCALES}/en.json`, { [titleKey]: title });
  addJsonKeys(plan, `${LOCALES}/vi.json`, { [titleKey]: viPlaceholder(title) });
  const entry = routesEntry(parsed);
  addRoutesEntry(plan, entry);
  return { titleKey, title, entry };
}

// ------------------------------------------------------------- admin page

/**
 * A console area (ENG-384): `features/admin-<name>`, the page `/admin/<name>` on the admin layout,
 * its title `admin.<name>.title`, the nav label `nav.admin.<key>` and an ADMIN_NAV entry.
 */
export function webAdminPage(plan, [name], flags) {
  assertName('admin area', name, KEBAB, 'support-tickets');
  const permission = flags.permission ?? 'ADMIN_WRITE';
  if (!/^[A-Z][A-Z0-9_]*$/.test(permission))
    throw new GenError('--permission is a PermissionKey member (SUPPORT_READ)');
  const icon = flags.icon ?? 'FileText';
  const feature = `admin-${name}`;
  webFeature(plan, [feature]);
  const { title, entry } = webPage(plan, [`admin/${name}`], { layout: 'admin', feature, title: flags.title });
  const navKey = `nav.admin.${entry.name}`;
  addJsonKeys(plan, `${LOCALES}/en.json`, { [navKey]: title });
  addJsonKeys(plan, `${LOCALES}/vi.json`, { [navKey]: viPlaceholder(title) });
  if (plan.exists(ROUTES_FILE)) {
    const item = `{ labelKey: '${navKey}', to: ROUTES.admin.${entry.name}, icon: '${icon}', permission: PermissionKey.${permission} },`;
    plan.edit(ROUTES_FILE, (text) =>
      /export const ADMIN_NAV = \[/.test(text)
        ? insertInBlock(text, /export const ADMIN_NAV = \[/, item, (block) => block.includes(`'${navKey}'`))
        : (plan.warn(`ADMIN_NAV not found; add ${item}`), text),
    );
  }
  if (!flags.permission)
    plan.warn('ADMIN_NAV entry uses PermissionKey.ADMIN_WRITE: pass --permission <KEY> for the real one');
  if (!flags.icon)
    plan.next(
      `pick the nav icon: '${icon}' is a placeholder (a new icon also goes in ADMIN_NAV_ICONS, nav-icons.ts)`,
    );
}

// ------------------------------------------------------------- composable

/** The generated tag module of an operation (Orval, `orval.config.ts`): member app or admin console. */
const serviceModule = (op) => `~/core/api/__generated__/${op.admin ? 'admin' : 'member'}/${op.tag}/${op.tag}`;
const apiName = (op) => `api${pascal(op.id)}`;
const serviceImport = (op) => `import { ${op.id} as ${apiName(op)} } from '${serviceModule(op)}';`;
/** `try { … } catch → errorFailure` of a member feature; a console area goes through `adminCall`. */
const attemptCall = (op, call) =>
  op.admin
    ? `return adminCall(() => ${call});`
    : `try {
      return { data: await ${call}, failure: null };
    } catch (error) {
      return { data: null, failure: errorFailure(error) };
    }`;
const errorsImport = (op, names) =>
  [
    `import { ${names.join(', ')} } from '~/core/api/api-errors';`,
    ...(op.admin ? ["import { adminCall } from '~/features/admin';"] : []),
  ].join('\n');

/** A read that fills screen state on mount (ENG-386): `data`, `loading`, `failure`, `refresh()`. */
function webQueryComposable(op, use) {
  const api = apiName(op);
  return `${serviceImport(op)}
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { onMounted, ref, shallowRef } from 'vue';

type Data = Awaited<ReturnType<typeof ${api}>>;

/** TODO: what ${use} reads (spec reference). */
export function ${use}(...args: Parameters<typeof ${api}>) {
  const data = shallowRef<Data | null>(null);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    loading.value = true;
    try {
      data.value = await ${api}(...args);
      failure.value = null;
    } catch (error) {
      failure.value = errorFailure(error);
    } finally {
      loading.value = false;
    }
  }

  onMounted(refresh);
  return { data, loading, failure, refresh };
}
`;
}

/** A one-shot read run on demand (ENG-433): \`get()\` hands the value back or its failure. */
function webGetComposable(op, use) {
  const api = apiName(op);
  return `${serviceImport(op)}
${errorsImport(op, op.admin ? ['type ActionResult'] : ['errorFailure', 'type ActionResult'])}

type Data = Awaited<ReturnType<typeof ${api}>>;

/** TODO: what ${use} reads (spec reference). Call \`get()\` from a handler. */
export function ${use}() {
  async function get(...args: Parameters<typeof ${api}>): Promise<ActionResult<Data>> {
    ${attemptCall(op, `${api}(...args)`)}
  }

  return { get };
}
`;
}

/** A page \`{ data, pageInfo }\` with \`first\` / \`after\` (ENG-61): \`rows\`, \`refresh()\`, \`loadMore()\`. */
function webPagedComposable(op, use) {
  const api = apiName(op);
  const pathArgs = op.pathParams.map((p) => camel(p));
  const params = [...pathArgs.map((p) => `${p}: string`), 'params: Params = {}'];
  return `${serviceImport(op)}
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { onMounted, ref, shallowRef } from 'vue';

type Page = Awaited<ReturnType<typeof ${api}>>;
type Row = NonNullable<Page['data']>[number];
type Params = Omit<NonNullable<Parameters<typeof ${api}>[${pathArgs.length}]>, 'first' | 'after'>;

/** TODO: page size (spec reference). */
const PAGE_SIZE = 20;

/** TODO: what ${use} lists (spec reference). */
export function ${use}(${params.join(', ')}) {
  const rows = shallowRef<Row[]>([]);
  const cursor = ref<string | null>(null);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function load(after: string | null) {
    loading.value = true;
    try {
      const page = await ${api}(${[...pathArgs, '{ ...params, first: PAGE_SIZE, ...(after ? { after } : {}) }'].join(', ')});
      rows.value = after ? [...rows.value, ...(page.data ?? [])] : (page.data ?? []);
      cursor.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
      failure.value = null;
    } catch (error) {
      failure.value = errorFailure(error);
    } finally {
      loading.value = false;
    }
  }

  const refresh = () => load(null);
  const loadMore = () => (cursor.value && !loading.value ? load(cursor.value) : Promise.resolve());

  onMounted(refresh);
  return { rows, cursor, loading, failure, refresh, loadMore };
}
`;
}

/** A write (ENG-433): the action returns its value or its failure, \`pending\` while it runs. */
function webMutationComposable(op, use) {
  const api = apiName(op);
  return `${serviceImport(op)}
${errorsImport(op, op.admin ? ['type ActionResult'] : ['errorFailure', 'type ActionResult'])}
import { ref } from 'vue';

type Data = Awaited<ReturnType<typeof ${api}>>;

/** TODO: what ${use} changes (spec reference). */
export function ${use}() {
  const pending = ref(false);

  async function ${op.id}(...args: Parameters<typeof ${api}>): Promise<ActionResult<Data>> {
    pending.value = true;
    try {
      ${attemptCall(op, `${api}(...args)`).replace(/\n/g, '\n  ')}
    } finally {
      pending.value = false;
    }
  }

  return { ${op.id}, pending };
}
`;
}

function webPlainComposable(use) {
  return `import { ref } from 'vue';

/** TODO: what ${use} does (spec reference). */
export function ${use}() {
  const value = ref<string | null>(null);
  return { value };
}
`;
}

/** Adds the operation's tag to MEMBER_TAGS / ADMIN_TAGS of `orval.config.ts` when it is not there. */
function addOrvalTag(plan, op) {
  const rel = `${WEB}/orval.config.ts`;
  if (!plan.exists(rel)) return plan.warn(`${rel} not found: generate the ${op.tag} tag yourself`);
  const list = op.admin ? 'ADMIN_TAGS' : 'MEMBER_TAGS';
  const changed = plan.edit(rel, (text) =>
    insertInBlock(text, new RegExp(`const ${list} = \\[`), `'${op.tag}',`, (block) =>
      block.includes(`'${op.tag}'`),
    ),
  );
  if (changed) plan.next(`pnpm --filter web api:generate   (the ${op.tag} tag is new in ${list})`);
}

/**
 * \`web:composable <feature> <use-name> [--operation <operationId>] [--get] [--export]\`: one
 * \`composables/use-<name>.ts\` (ENG-381, ENG-383). With \`--operation\` it calls the generated service of
 * that operation (\`apps/rust-api/openapi.yaml\`, Orval tag module): a member feature catches into
 * \`errorFailure\`, a console area (features/admin-*) goes through \`adminCall\` (ENG-384). A GET fills
 * state on mount (\`--get\`: a one-shot \`get()\`), a GET with \`first\` / \`after\` is a page, any other
 * method an action. \`--export\` adds it to the barrel.
 */
export function webComposable(plan, [feature, rawName], flags) {
  assertName('feature', feature, KEBAB, 'chats');
  const dir = `${APP}/features/${feature}`;
  if (!plan.exists(`${dir}/index.ts`))
    throw new GenError(`feature "${feature}" not found: pnpm gen web:feature ${feature}`);
  const stem = (rawName ?? '').replace(/\.ts$/, '').replace(/^use-/, '');
  assertName('composable name', stem, KEBAB, 'match-detail');
  const use = `use${pascal(stem)}`;
  let source = webPlainComposable(use);
  if (flags.operation) {
    const op = readOperation(plan, flags.operation);
    if (op.tag === 'realtime')
      throw new GenError('realtime events come through ~/core/api/realtime, not a generated service');
    const staff = feature.startsWith('admin-');
    if (op.admin !== staff)
      throw new GenError(
        staff
          ? `${op.id} is a member operation: a console area (features/admin-*) runs admin operations`
          : `${op.id} is a staff operation: generate it in a console area, features/admin-<area> (ENG-384)`,
      );
    if (flags.get && op.kind !== 'query') throw new GenError('--get is for a GET operation');
    source =
      op.kind === 'mutation'
        ? webMutationComposable(op, use)
        : op.paged
          ? webPagedComposable(op, use)
          : flags.get || op.admin
            ? webGetComposable(op, use)
            : webQueryComposable(op, use);
    addOrvalTag(plan, op);
  }
  plan.createNew(`${dir}/composables/use-${stem}.ts`, source);
  plan.remove(`${dir}/composables/.gitkeep`);
  if (flags.export)
    plan.edit(`${dir}/index.ts`, (text) =>
      appendLine(text, `export { ${use} } from './composables/use-${stem}';`),
    );
  plan.next(
    `call ${use} from a view or component${flags.export ? ` (other features: ~/features/${feature})` : ' of the feature'}; views never import a generated service (ENG-386)`,
  );
}
