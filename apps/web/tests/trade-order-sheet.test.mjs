// OXB-15.52 (XUI-10, XUI-15, XUI-33): a phone has one way to buy or sell, the pinned bar, which
// opens the order form in a bottom sheet; wider screens keep the form on the page and have no bar.
// Plain `node --test`: Node strips the types, so only modules with no `~` import are loaded; the
// markup is read from the source.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
const layout = () => import('../app/shared/utils/phone-layout.ts');
const SCREENS = { spot: 'SpotOrderForm', futures: 'FuturesOrderForm' };

test('the sheet and both screens switch from phone to desktop at the same width', async () => {
  const { PHONE_MAX_WIDTH, PHONE_QUERY } = await layout();
  assert.equal(PHONE_QUERY, `(max-width: ${PHONE_MAX_WIDTH}px)`);
  for (const screen of Object.keys(SCREENS)) {
    const view = read(`app/views/app/trade/${screen}/[symbol]/view.vue`);
    // the bar is off by default and on only inside the phone media query
    assert.match(view, /\.mobile-bar(,\s*\.mobile-tabs)?\s*\{\s*display: none;/, screen);
    assert.ok(view.includes(`@media (max-width: ${PHONE_MAX_WIDTH}px)`), screen);
  }
});

test('the order form sits in the order sheet and the bar opens it on its side', () => {
  for (const [screen, form] of Object.entries(SCREENS)) {
    const view = read(`app/views/app/trade/${screen}/[symbol]/view.vue`);
    assert.match(
      view,
      new RegExp(`<TradeOrderSheet v-model:open="ordering"[^>]*>[^<]*<${form}[^A-Za-z]`),
      screen,
    );
    assert.match(view, /@click="openOrder\('BUY'\)"/, screen);
    assert.match(view, /@click="openOrder\('SELL'\)"/, screen);
    assert.doesNotMatch(view, /scrollIntoView/, screen);
  }
});

test('the form is inline on a wide screen and moved into the sheet on a phone', () => {
  const sheet = read('app/shared/components/trade-order-sheet.vue');
  assert.match(sheet, /useMediaQuery\(PHONE_QUERY\)/);
  assert.match(sheet, /<Teleport [^>]*:disabled="!\(phone && target\)"/);
  assert.match(sheet, /v-show="!phone \|\| target"/);
  assert.equal(sheet.match(/<slot\b/g).length, 1, 'one form, never mounted twice');
  assert.match(sheet, /<SheetContent\s+side="bottom"/);
  assert.match(sheet, /env\(safe-area-inset-bottom\)/);
});

test('only a downward swipe past the threshold closes the sheet', async () => {
  const { isCloseSwipe, SWIPE_CLOSE_PX } = await layout();
  assert.equal(isCloseSwipe(100, 100 + SWIPE_CLOSE_PX), true);
  assert.equal(isCloseSwipe(100, 99 + SWIPE_CLOSE_PX), false);
  assert.equal(isCloseSwipe(300, 100), false);
});

test('a select of the form opens above the sheet', () => {
  // the form mounts before the sheet, so its dropdown is earlier in the body than the overlay
  assert.match(read('app/shared/ui/select/SelectContent.vue'), /z-\(--z-popover\)/);
});

test('the futures type and time-in-force row stacks on a phone like spot', () => {
  const src = readFileSync(
    new URL('../app/features/futures-trade/components/futures-order-form.vue', import.meta.url),
    'utf8',
  );
  assert.match(
    src,
    /grid-cols-\[repeat\(auto-fit,minmax\(12rem,1fr\)\)\][^"]*">\s*<div class="flex flex-col gap-1">\s*<Label for="perp-kind">/,
  );
});
