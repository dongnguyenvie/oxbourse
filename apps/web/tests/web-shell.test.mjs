// XUI-26..28, ENG-385, ENG-410, ENG-140, ENG-534 (OXB-15.22): unprefixed app routes, the home
// links, the live binary screen, exact versions, token colours and normalised inputs. Plain
// `node --test`: Node strips the types, so only modules with no runtime import are loaded; the
// screen's wiring is read from the source.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const messages = (lang) => JSON.parse(read(`i18n/locales/${lang}.json`));
const files = (dir) =>
  readdirSync(new URL(`../${dir}`, import.meta.url), { recursive: true, withFileTypes: false }).map(
    (name) => `${dir}/${String(name).replaceAll('\\', '/')}`,
  );

test('every app, admin, sign-in and onboarding page stays unprefixed (ENG-385)', () => {
  const config = read('nuxt.config.ts');
  const pages = files('app/pages')
    .filter((f) => f.endsWith('.vue'))
    .map((f) => f.slice('app/pages/'.length, -'.vue'.length))
    .filter((p) => /^(app|admin|sign-in|onboarding)\//.test(p));
  const missing = pages.filter(
    (p) => !config.includes(`'${p}': false`) && !new RegExp(`^\\s+${p}: false`, 'm').test(config),
  );
  assert.deepEqual(missing, []);
});

test('the home screen links to every demo screen, in EN and VI (XUI-27)', () => {
  const view = read('app/views/app/home/view.vue');
  for (const route of ['tradeSpotDetail', 'tradeFuturesDetail', 'tradeBinary', 'copy', 'wallet'])
    assert.match(view, new RegExp(`ROUTES\\.app\\.${route}\\b`), route);
  assert.match(view, /faucet\.enabled/);
  for (const lang of ['en', 'vi'])
    for (const key of ['spot', 'futures', 'binary', 'copy', 'wallet', 'faucet']) {
      const card = messages(lang).app.home.links[key];
      assert.ok(card?.title && card.body, `${lang} ${key}`);
    }
});

test('a late round frame never moves a round back or lowers its totals (BIN-25)', async () => {
  const { mergeRound } = await import('../app/features/binary/binary-merge.ts');
  const round = (status, upStake, downStake) => ({ id: 'r', status, upStake, downStake });
  const open = round('open', '100', '40');
  assert.deepEqual(mergeRound(undefined, open), open);
  assert.deepEqual(mergeRound(open, round('open', '90', '50')), round('open', '100', '50'));
  const locked = round('locked', '100', '40');
  assert.equal(mergeRound(locked, open).status, 'locked');
  assert.equal(mergeRound(open, locked).status, 'locked');
  assert.equal(mergeRound(round('void', '0', '0'), round('settled', '0', '0')).status, 'void');
});

test('a gap on the round stream refetches the rounds (XUI-26, MKD-21)', async () => {
  const { isGapOf } = await import('../app/features/binary/binary-merge.ts');
  const frame = { type: 'gap', data: { stream: 'binary.round.BTCUSDT1M', dropped: 2 } };
  assert.equal(isGapOf(frame, 'binary.round.BTCUSDT1M'), true);
  assert.equal(isGapOf(frame, 'binary.round.BTCUSDT5M'), false);
  assert.equal(isGapOf({ type: 'gap' }, 'binary.round.BTCUSDT1M'), false);
  assert.match(read('app/features/binary/composables/use-binary-rounds.ts'), /useRealtimeEvent\(\s*'gap'/);
});

test('my binary orders show loading and a failed read (XUI-26)', () => {
  const view = read('app/views/app/trade/binary/[symbol]/view.vue');
  assert.match(view, /:loading="orders\.loading\.value"/);
  assert.match(view, /orders\.failure\.value/);
  const list = read('app/features/binary/components/binary-order-list.vue');
  assert.match(list, /<LoadError/);
  assert.match(list, /<Skeleton/);
});

test('the binary book lives in a Pinia store, not useState (ENG-410)', () => {
  assert.match(read('app/features/binary/binary-store.ts'), /defineStore\('binary'/);
  for (const file of files('app').filter((f) => /\.(ts|vue)$/.test(f) && !f.includes('__generated__')))
    assert.doesNotMatch(read(file), /\buseState\s*[<(]/, file);
});

test('the web pins exact versions (ENG-534)', () => {
  const pkg = JSON.parse(read('package.json'));
  const ranged = Object.entries({ ...pkg.dependencies, ...pkg.devDependencies }).filter(
    ([, v]) => !/^(workspace:\*|\d+\.\d+\.\d+(-[\w.]+)?)$/.test(v),
  );
  assert.deepEqual(ranged, []);
});

test('the chart and the futures screens use theme tokens only (ENG-140)', () => {
  for (const file of [
    'app/features/chart/components/candle-chart.vue',
    'app/features/futures-trade/components/futures-order-form.vue',
    'app/views/app/trade/futures/[symbol]/view.vue',
  ])
    assert.doesNotMatch(read(file), /text-white|'#[0-9a-fA-F]{3,8}'/, file);
});

test('admin identifiers are normalised as typed (XUI-28)', () => {
  assert.match(read('app/features/admin-markets/components/create-dialog.vue'), /\.toUpperCase\(\)/);
  assert.match(read('app/views/admin/assets/network-dialog.vue'), /\.trim\(\)\.toLowerCase\(\)/);
});

test('the admin positions side reads its label whatever the case of the value', () => {
  assert.match(
    read('app/views/admin/futures-risk/positions-tab.vue'),
    /r\.position\.direction\.toUpperCase\(\)/,
  );
});
