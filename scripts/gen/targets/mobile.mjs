/**
 * Mobile targets (engineering.md *Mobile structure*, ENG-490..498; ENG-108, ENG-111).
 * Routes in `apps/mobile/app/` stay thin; screens, hooks and messages live in the feature; the API
 * is the service layer Orval generates into `src/core/api/__generated__/<tag>/`.
 */
import { readOperation } from '../lib/openapi-op.mjs';
import { appendLine, insertInBlock, viPlaceholder } from '../lib/edit.mjs';
import { GenError, KEBAB, assertName, camel, pascal, sentence, singular } from '../lib/names.mjs';

const MOBILE = 'apps/mobile';
const FEATURES = `${MOBILE}/src/features`;
const ROUTES_FILE = `${MOBILE}/src/core/navigation/routes.ts`;
const I18N_MERGE = { en: `${MOBILE}/src/i18n/en.ts`, vi: `${MOBILE}/src/i18n/vi.ts` };

const featureDir = (name) => `${FEATURES}/${name}`;

/** Adds `key: value` as the last property of the `export const <lang> = { … }` literal. */
function addMessage(plan, rel, lang, key, valueSource) {
  plan.edit(rel, (text) => {
    if (new RegExp(`^  ${key}:`, 'm').test(text)) {
      plan.warn(`${rel} already has "${key}", kept`);
      return text;
    }
    return insertInBlock(
      text,
      new RegExp(`export const ${lang}(: typeof en)? = \\{`),
      `${key}: ${valueSource},`,
    );
  });
}

// ---------------------------------------------------------------- feature

/**
 * A feature folder: barrel and `i18n/en.ts` + `vi.ts` merged in `src/i18n` (ENG-493, ENG-494).
 * `screens/`, `components/` and `hooks/` appear when a file is written into them (ENG-376).
 */
export function mobileFeature(plan, [name], flags) {
  assertName('feature name', name, KEBAB, 'badges');
  const dir = featureDir(name);
  if (plan.exists(`${dir}/index.ts`)) throw new GenError(`${dir} already exists; nothing written`);
  const ns = camel(name);
  const title = flags.title ?? sentence(name);
  plan.create(
    `${dir}/index.ts`,
    `// Public API of the ${name} feature (ENG-378): screens for routes, hooks other features use.\nexport {};\n`,
  );
  plan.create(`${dir}/i18n/en.ts`, `export const en = {\n  title: ${JSON.stringify(title)},\n};\n`);
  plan.create(
    `${dir}/i18n/vi.ts`,
    `import type { en } from './en';\n\nexport const vi: typeof en = {\n  title: ${JSON.stringify(viPlaceholder(title))},\n};\n`,
  );
  for (const [lang, rel] of Object.entries(I18N_MERGE)) {
    plan.edit(rel, (text) => {
      if (text.includes(`@/features/${name}/i18n/${lang}'`)) return text;
      const imported = text.replace(
        /((?:^import \{ \w+ as \w+ \} from '@\/features\/[^']+';\n)+)/m,
        `$1import { ${lang} as ${ns} } from '@/features/${name}/i18n/${lang}';\n`,
      );
      if (imported === text) throw new GenError(`no feature imports found in ${rel}`);
      const head = lang === 'en' ? /export const en = \{/ : /export const vi: Resources = \{/;
      return insertInBlock(imported, head, `${ns},`, (block) => new RegExp(`^\\s+${ns},`, 'm').test(block));
    });
  }
}

// ----------------------------------------------------------------- screen

function parseRoute(raw) {
  const route = (raw ?? '').replace(/\.tsx$/, '').replace(/^\/+|\/+$/g, '');
  if (!route) throw new GenError('route is empty');
  const segments = route.split('/');
  const params = [];
  for (const seg of segments) {
    if (/^\(.+\)$/.test(seg)) continue;
    const m = seg.match(/^\[([A-Za-z_]\w*)\]$/);
    if (m) params.push(m[1]);
    else if (seg.startsWith('[') || seg.startsWith('_') || seg.startsWith('+'))
      throw new GenError(`unsupported segment "${seg}": plain [param] and (group) segments only`);
    else if (!KEBAB.test(seg)) throw new GenError(`segment "${seg}" must be kebab-case`);
  }
  // The URL drops groups and a trailing index (ENG-108: paths carry no group prefix).
  const urlSegments = segments.filter((s) => !/^\(.+\)$/.test(s) && s !== 'index');
  const statics = urlSegments.filter((s) => !s.startsWith('['));
  return { route, segments, params, urlSegments, statics };
}

/** `settings/badges` → `badges`; `badges/[badgeId]` → `badge-detail` (ENG-492 names a screen by what it shows). */
function screenNameOf({ urlSegments, statics }) {
  const last = urlSegments.at(-1);
  if (!last) throw new GenError('cannot name a screen for the root route: pass --name');
  if (last.startsWith('[')) return `${singular(statics.at(-1) ?? 'item')}-detail`;
  return last;
}

export function mobileScreen(plan, [rawRoute], flags) {
  if (!rawRoute)
    throw new GenError(
      'usage: pnpm gen mobile:screen <route> [--feature <f>] [--name <screen>] [--title "English title"]',
    );
  const parsed = parseRoute(rawRoute);
  const feature = flags.feature ?? parsed.statics[0];
  if (!feature || !plan.exists(`${featureDir(feature)}/index.ts`))
    throw new GenError(
      `feature "${feature ?? ''}" not found: pass --feature <f> or run pnpm gen mobile:feature ${feature ?? '<f>'}`,
    );
  const name = flags.name ?? screenNameOf(parsed);
  assertName('screen name', name, KEBAB, 'badge-detail');
  const Screen = `${pascal(name)}Screen`;
  const ns = camel(feature);
  const key = camel(name);
  const title = flags.title ?? sentence(name);
  const { params } = parsed;
  const dir = featureDir(feature);

  // Route file (ENG-490, ENG-491): params become props, nothing else.
  const routeRel = `${MOBILE}/app/${parsed.route}.tsx`;
  const route = params.length
    ? [
        "import { useLocalSearchParams } from 'expo-router';",
        `import { ${Screen} } from '@/features/${feature}';`,
        '',
        `export default function ${pascal(name)}Route() {`,
        `  const { ${params.join(', ')} } = useLocalSearchParams<{ ${params.map((p) => `${p}: string`).join('; ')} }>();`,
        `  return <${Screen} ${params.map((p) => `${p}={${p}}`).join(' ')} />;`,
        '}',
        '',
      ].join('\n')
    : `export { ${Screen} as default } from '@/features/${feature}';\n`;
  plan.createNew(routeRel, route);

  // Screen file (ENG-492).
  const props = params.length
    ? `{ ${params.join(', ')} }: { ${params.map((p) => `${p}: string`).join('; ')} }`
    : '';
  plan.createNew(
    `${dir}/screens/${name}-screen.tsx`,
    [
      "import { ScrollView } from 'react-native';",
      "import { useTranslation } from 'react-i18next';",
      "import { Text } from '@/shared/ui/text';",
      '',
      `/** ${title} (TODO: spec reference). */`,
      `export function ${Screen}(${props}) {`,
      '  const { t } = useTranslation();',
      '  return (',
      '    <ScrollView',
      '      contentInsetAdjustmentBehavior="automatic"',
      '      className="bg-background"',
      '      contentContainerClassName="gap-4 p-5 pb-12"',
      '    >',
      `      <Text>{t('${ns}.${key}.title')}</Text>`,
      ...params.map((p) => `      <Text className="text-muted-foreground">{${p}}</Text>`),
      '    </ScrollView>',
      '  );',
      '}',
      '',
    ].join('\n'),
  );

  // Barrel: the screen is exported for its route (ENG-492); drop the empty `export {}` stub.
  plan.edit(`${dir}/index.ts`, (text) =>
    appendLine(
      text.replace(/^export \{\};\n?/m, ''),
      `export { ${Screen} } from './screens/${name}-screen';`,
    ),
  );

  // Messages (ENG-493): `<feature>.<screen>.title` in both languages.
  addMessage(plan, `${dir}/i18n/en.ts`, 'en', key, `{ title: ${JSON.stringify(title)} }`);
  addMessage(plan, `${dir}/i18n/vi.ts`, 'vi', key, `{ title: ${JSON.stringify(viPlaceholder(title))} }`);

  // routes (ENG-108): a constant for a fixed path, a builder for a path with params.
  const path = `/${parsed.urlSegments.join('/')}`;
  const value = params.length
    ? `(${params.map((p) => `${p}: string`).join(', ')}): Href => ({ pathname: '${path}', params: { ${params.join(', ')} } })`
    : `'${path}'`;
  plan.edit(ROUTES_FILE, (text) => {
    if (new RegExp(`^  ${key}:`, 'm').test(text) || text.includes(`'${path}'`)) {
      plan.warn(`routes already has ${key} or ${path}; add the entry yourself`);
      return text;
    }
    return insertInBlock(text, /export const routes = \{/, `${key}: ${value},`);
  });

  plan.next(`navigate with routes.${key}${params.length ? `(${params.join(', ')})` : ''} (ENG-108)`);
  plan.next(
    `set the header title in the folder's _layout.tsx: <Stack.Screen name="…" options={{ title: t('${ns}.${key}.title') }} /> (ENG-495)`,
  );
  plan.next('pnpm --filter mobile typecheck   (regenerates the typed routes)');
}

// ------------------------------------------------------------------- hook

/** `use-match-detail` or `match-detail` → `match-detail` (the file is `use-<name>.ts`). */
function hookStem(raw, example) {
  const stem = (raw ?? '').replace(/\.ts$/, '').replace(/^use-/, '');
  assertName('hook name', stem, KEBAB, example);
  return stem;
}

/** The generated tag module of an operation (Orval, `orval.config.ts`). */
const serviceModule = (op) => `@/core/api/__generated__/${op.tag}/${op.tag}`;
const apiName = (op) => `api${pascal(op.id)}`;

/** A read that drives a screen: the generated React Query hook; `data`, `loading`, `error`, `reload`. */
function mobileQueryHook(op, Hook) {
  const generated = `use${pascal(op.id)}`;
  const pathArgs = op.pathParams.map((p) => camel(p));
  const withParams = op.queryParams.length > 0;
  const params = [...pathArgs.map((p) => `${p}: string`)];
  if (withParams) params.push(`params?: Parameters<typeof ${op.id}>[${pathArgs.length}]`);
  const imports = [`${generated} as ${generated}Query`, ...(withParams ? [`type ${op.id}`] : [])];
  return [
    `import { ${imports.join(', ')} } from '${serviceModule(op)}';`,
    "import { readApiError } from '@/core/api';",
    '',
    `/** TODO: what ${Hook} reads (spec reference). */`,
    `export function ${Hook}(${params.join(', ')}) {`,
    `  const query = ${generated}Query(${[...pathArgs, ...(withParams ? ['params'] : [])].join(', ')});`,
    '  return {',
    '    data: query.data,',
    '    loading: query.isPending,',
    '    error: query.error ? readApiError(query.error) : null,',
    '    reload: query.refetch,',
    '  };',
    '}',
    '',
  ].join('\n');
}

/** A page `{ data, pageInfo }` with `first` / `after` (ENG-61): `rows`, `refresh`, `loadMore`. */
function mobilePagedHook(op, Hook) {
  const api = apiName(op);
  const pathArgs = op.pathParams.map((p) => camel(p));
  const call = [...pathArgs, '{ first: PAGE_SIZE, ...(after ? { after } : {}) }'].join(', ');
  return `import { useCallback, useEffect, useState } from 'react';
import { ${op.id} as ${api} } from '${serviceModule(op)}';
import { readApiError, type ApiError } from '@/core/api';

type Page = Awaited<ReturnType<typeof ${api}>>;
type Row = NonNullable<Page['data']>[number];

/** TODO: page size (spec reference). */
const PAGE_SIZE = 20;

/** TODO: what ${Hook} lists (spec reference). */
export function ${Hook}(${pathArgs.map((p) => `${p}: string`).join(', ')}) {
  const [rows, setRows] = useState<Row[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<ApiError | null>(null);

  const load = useCallback(async (after: string | null) => {
    setLoading(true);
    try {
      const page = await ${api}(${call});
      setRows((held) => (after ? [...held, ...(page.data ?? [])] : (page.data ?? [])));
      setCursor(page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null);
      setError(null);
    } catch (caught) {
      setError(readApiError(caught));
    } finally {
      setLoading(false);
    }
  }, [${pathArgs.join(', ')}]);

  useEffect(() => {
    void load(null);
  }, [load]);

  const refresh = useCallback(() => load(null), [load]);
  const loadMore = useCallback(
    () => (cursor && !loading ? load(cursor) : Promise.resolve()),
    [cursor, loading, load],
  );
  return { rows, loading, error, refresh, loadMore, hasMore: cursor !== null };
}
`;
}

/** A write (ENG-371, ENG-372): the action returns a `Result`, `pending` while it runs. */
function mobileMutationHook(op, Hook) {
  const api = apiName(op);
  return `import { ${op.id} as ${api} } from '${serviceModule(op)}';
import { attempt, usePending, type Result } from '@/core/api';

type Data = Awaited<ReturnType<typeof ${api}>>;

/** TODO: what ${Hook} changes (spec reference). */
export function ${Hook}() {
  const { pending, track } = usePending();
  const ${op.id} = (...args: Parameters<typeof ${api}>): Promise<Result<Data>> =>
    track(() => attempt(() => ${api}(...args)));
  return { ${op.id}, pending };
}
`;
}

function mobilePlainHook(Hook) {
  return [
    "import { useState } from 'react';",
    '',
    `/** TODO: what ${Hook} does (spec reference). */`,
    `export function ${Hook}() {`,
    '  const [value, setValue] = useState<string | null>(null);',
    '  return { value, setValue };',
    '}',
    '',
  ].join('\n');
}

/** Adds the operation's tag to MEMBER_TAGS of `orval.config.ts` when it is not there. */
function addOrvalTag(plan, op) {
  const rel = `${MOBILE}/orval.config.ts`;
  if (!plan.exists(rel)) return plan.warn(`${rel} not found: generate the ${op.tag} tag yourself`);
  const changed = plan.edit(rel, (text) =>
    insertInBlock(text, /const MEMBER_TAGS = \[/, `'${op.tag}',`, (block) => block.includes(`'${op.tag}'`)),
  );
  if (changed) plan.next(`pnpm --filter mobile api:generate   (the ${op.tag} tag is new in MEMBER_TAGS)`);
}

/**
 * `mobile:hook <feature> <use-name> [--operation <operationId>] [--export]`: `hooks/use-<name>.ts` of a
 * feature (ENG-376, ENG-392). With `--operation` it calls the generated service of that operation
 * (`apps/rust-api/openapi.yaml`, Orval tag module): a GET through its React Query hook, a GET with
 * `first` / `after` as a page, any other method as an action in `usePending` returning a `Result`
 * (ENG-370..372); `--export` lists it in the barrel for other features (ENG-378, ENG-393).
 */
export function mobileHook(plan, [feature, rawName], flags) {
  assertName('feature', feature, KEBAB, 'chats');
  if (!plan.exists(`${featureDir(feature)}/index.ts`))
    throw new GenError(`feature "${feature}" not found: pnpm gen mobile:feature ${feature}`);
  const stem = hookStem(rawName, 'match-detail');
  const Hook = `use${pascal(stem)}`;
  const rel = `${featureDir(feature)}/hooks/use-${stem}.ts`;
  let source = mobilePlainHook(Hook);
  if (flags.operation) {
    const op = readOperation(plan, flags.operation);
    if (op.admin) throw new GenError(`${op.id} is a staff operation: only the web admin console runs it`);
    if (op.tag === 'realtime')
      throw new GenError(
        'realtime events come through useRealtimeEvent (@/core/api), not a generated service',
      );
    source =
      op.kind === 'mutation'
        ? mobileMutationHook(op, Hook)
        : op.paged
          ? mobilePagedHook(op, Hook)
          : mobileQueryHook(op, Hook);
    addOrvalTag(plan, op);
  }
  plan.createNew(rel, source);
  if (flags.export)
    plan.edit(`${featureDir(feature)}/index.ts`, (text) =>
      appendLine(text.replace(/^export \{\};\n?/m, ''), `export { ${Hook} } from './hooks/use-${stem}';`),
    );
  const via = flags.export ? ` or another feature through @/features/${feature}` : '';
  plan.next(
    `call ${Hook} from a screen or component of ${feature}${via} (ENG-370); knip fails on an unused hook or barrel entry (ENG-393)`,
  );
}
