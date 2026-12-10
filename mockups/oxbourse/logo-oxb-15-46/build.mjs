#!/usr/bin/env node
/**
 * The three Oxbourse logo options (OXB-15.46) and everything made from the chosen one.
 *
 *   node mockups/oxbourse/logo-oxb-15-46/build.mjs            # option SVGs and options.html
 *   node mockups/oxbourse/logo-oxb-15-46/build.mjs --apply a  # also write the web app's icons
 *
 * Rasterising uses playwright-core with an installed Chrome or Edge (BROWSER_CHANNEL).
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '../../..');
const PUBLIC = join(ROOT, 'apps/web/public');
const MARK_VUE = join(ROOT, 'apps/web/app/shared/components/brand-mark.vue');

const GOLD = '#F0B90B';
const NIGHT = '#0B0E11';

/** Every mark is drawn on a 32 x 32 grid in one colour (`currentColor`). */
const OPTIONS = {
  a: {
    slug: 'a-rising-ox',
    name: 'Rising ox',
    idea: 'An ox head with an up arrow cut out of its face: the animal and the market direction in one solid shape that holds at 16 px.',
    body: [
      '<path fill="currentColor" d="M9.5 17.5C3 16 .5 9.5 2.5 1.5c2 6 5.5 8.5 11 9Z"/>',
      '<path fill="currentColor" d="M22.5 17.5C29 16 31.5 9.5 29.5 1.5c-2 6-5.5 8.5-11 9Z"/>',
      '<path fill="currentColor" fill-rule="evenodd" d="M10.5 10h11q4 0 4 4v7L20 31h-8L6.5 21v-7q0-4 4-4ZM16 13.5l-6 7h3.75V27h4.5v-6.5H22Z"/>',
    ],
  },
  b: {
    slug: 'b-candle-horns',
    name: 'Candle horns',
    idea: 'Two candlesticks stand in for the horns above a chevron muzzle. The most literal market reference.',
    body: [
      '<path fill="currentColor" d="M5.5 1h3v4H11v11H8.5v3h-3v-3H3V5h2.5ZM23.5 1h3v4H29v11h-2.5v3h-3v-3H21V5h2.5Z"/>',
      '<path fill="currentColor" d="M5 20.5h6l5 3.5 5-3.5h6L19.5 31h-7Z"/>',
    ],
  },
  c: {
    slug: 'c-breakout',
    name: 'Breakout',
    idea: 'An open O with a price line that breaks out of it. Reads as a trading product first, an ox second.',
    body: [
      '<path fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="round" d="M16.5 5A11.500 11.500 0 1 0 28 16.500"/>',
      '<path fill="none" stroke="currentColor" stroke-width="3.500" stroke-linecap="round" stroke-linejoin="round" d="m10 21 5-6 4 3.500L28 6"/>',
      '<path fill="none" stroke="currentColor" stroke-width="3.500" stroke-linecap="round" stroke-linejoin="round" d="M21.500 5H29v7.500"/>',
    ],
  },
};

const glyph = (key, color) => OPTIONS[key].body.join('').replaceAll('currentColor', color);

const markSvg = (key) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">${OPTIONS[key].body.join('')}</svg>\n`;

/** A square icon: `scale` is the share of the tile the 32-grid mark covers, `radius` is in 32nds. */
function iconSvg(key, { fg = GOLD, bg = NIGHT, scale = 0.82, radius = 7 } = {}) {
  const offset = (32 * (1 - scale)) / 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="${radius}" fill="${bg}"/><g transform="translate(${offset.toFixed(2)} ${offset.toFixed(2)}) scale(${scale})">${glyph(key, fg)}</g></svg>\n`;
}

function writeOptionFiles() {
  for (const [key, option] of Object.entries(OPTIONS)) {
    const dir = join(HERE, option.slug);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, 'mark.svg'), markSvg(key));
    writeFileSync(join(dir, 'icon-dark.svg'), iconSvg(key));
    writeFileSync(join(dir, 'icon-light.svg'), iconSvg(key, { fg: NIGHT, bg: GOLD }));
  }
}

/** Writes a text file the way `pnpm format:check` wants it. */
async function writeFormatted(file, source) {
  const prettier = createRequire(join(ROOT, 'package.json'))('prettier');
  const config = await prettier.resolveConfig(file);
  writeFileSync(file, await prettier.format(source, { ...config, filepath: file }));
}

function optionsPage() {
  const sizes = [16, 32, 64, 180];
  const sized = (svg, px) => svg.replace('<svg ', `<svg width="${px}" height="${px}" `);
  const ground = (key, theme) => {
    const light = theme === 'light';
    const svg = iconSvg(key, light ? { fg: NIGHT, bg: GOLD } : {});
    return `<div class="ground ${theme}">
      <p class="label">${light ? 'Light theme' : 'Dark theme'}</p>
      <div class="sizes">${sizes
        .map((px) => `<figure>${sized(svg, px)}<figcaption>${px} px</figcaption></figure>`)
        .join('')}</div>
      <div class="lockup">${sized(svg, 40)}<span>Oxbourse</span></div>
      <div class="tab">${sized(svg, 16)}<span>Oxbourse · Trade</span><i>×</i></div>
    </div>`;
  };
  const sections = Object.entries(OPTIONS)
    .map(
      ([key, o]) => `<section>
    <header><h2>${key.toUpperCase()}. ${o.name}</h2>${key === 'a' ? '<span class="pick">Applied in the app</span>' : ''}</header>
    <p>${o.idea}</p>
    <div class="grounds">${ground(key, 'dark')}${ground(key, 'light')}</div>
  </section>`,
    )
    .join('\n');
  return `<title>Oxbourse logo options</title>
<meta name="claude:viewport-fit-sides" content="cover">
<style>
/* One column of options; each shows the same specimen on a dark and a light ground. */
:root { --bg:#f5f5f5; --fg:#1e2329; --soft:#5e6673; --line:#dfe2e7; --accent:#f0b90b;
  --night:#0b0e11; --night-fg:#eaecef; --night-soft:#848e9c; --night-line:#2b3139;
  --day:#ffffff; --day-fg:#1e2329; --day-soft:#5e6673; --day-line:#eaecef; --on-accent:#0b0e11;
  --font:Inter,system-ui,-apple-system,'Segoe UI',Roboto,sans-serif; }
@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) { --bg:#181a20; --fg:#eaecef; --soft:#a3adbb; --line:#2b3139; color-scheme:dark } }
:root[data-theme="dark"] { --bg:#181a20; --fg:#eaecef; --soft:#a3adbb; --line:#2b3139; color-scheme:dark }
body { background:var(--bg); color:var(--fg); font:15px/1.5 var(--font); margin:0; }
main { max-width:960px; margin:0 auto; padding-block:32px 48px; padding-left:max(16px,env(safe-area-inset-left,0px)); padding-right:max(16px,env(safe-area-inset-right,0px)); display:grid; gap:40px; }
h1 { font-size:28px; margin:0 0 6px; letter-spacing:-.02em; }
h2 { font-size:19px; margin:0; }
p { margin:4px 0 12px; color:var(--soft); max-width:65ch; }
section { border-top:1px solid var(--line); padding-top:20px; min-width:0; }
section > header { display:flex; flex-wrap:wrap; align-items:center; gap:10px; }
.pick { background:var(--accent); color:var(--on-accent); font-size:11px; font-weight:800; border-radius:4px; padding:2px 8px; }
.grounds { display:grid; grid-template-columns:repeat(auto-fit,minmax(320px,1fr)); gap:12px; }
@media (max-width:420px) { .grounds { grid-template-columns:1fr; } }
.ground { border-radius:8px; padding:16px; display:grid; gap:18px; min-width:0; }
.ground.dark { background:var(--night); color:var(--night-fg); --muted:var(--night-soft); --rule:var(--night-line); }
.ground.light { background:var(--day); color:var(--day-fg); --muted:var(--day-soft); --rule:var(--day-line); }
.label { margin:0; font-size:12px; color:var(--muted); }
.sizes { display:flex; flex-wrap:wrap; align-items:flex-end; gap:16px; }
figure { margin:0; display:grid; justify-items:center; gap:6px; }
figure svg { display:block; max-width:100%; }
figcaption { font-size:11px; color:var(--muted); font-variant-numeric:tabular-nums; }
.lockup { display:flex; align-items:center; gap:10px; font-size:28px; font-weight:800; letter-spacing:-.025em; border-top:1px solid var(--rule); padding-top:16px; }
.tab { display:flex; align-items:center; gap:8px; border:1px solid var(--rule); border-radius:8px 8px 0 0; padding:7px 10px; font-size:12px; width:200px; max-width:100%; }
.tab span { flex:1; }
.tab i { font-style:normal; color:var(--muted); }
</style>
<main>
  <div>
    <h1>Oxbourse logo options</h1>
    <p>Three original marks in gold #F0B90B and near-black #0B0E11. A is applied in the web app. The other two can be switched in with one command.</p>
  </div>
  ${sections}
</main>
`;
}

/** An .ico holding PNG images (every current browser reads PNG entries). */
function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  images.forEach(({ size, png }, i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(size, at);
    head.writeUInt8(size, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });
  return Buffer.concat([head, ...images.map((i) => i.png)]);
}

function ogHtml(key) {
  const require = createRequire(join(ROOT, 'apps/web/package.json'));
  const fontDir = dirname(require.resolve('@fontsource-variable/inter/package.json'));
  const font = readFileSync(join(fontDir, 'files/inter-latin-wght-normal.woff2')).toString('base64');
  const mark = iconSvg(key, { fg: NIGHT, bg: GOLD }).replace('<svg ', '<svg width="240" height="240" ');
  return `<style>
@font-face { font-family:I; src:url(data:font/woff2;base64,${font}) format('woff2'); font-weight:100 900; }
body { margin:0; width:1200px; height:630px; background:${NIGHT}; font-family:I; display:flex; align-items:center; gap:56px; padding-left:100px; box-sizing:border-box; }
h1 { margin:0; color:#EAECEF; font-size:112px; font-weight:800; letter-spacing:-.03em; line-height:1.05; }
p { margin:14px 0 0; color:${GOLD}; font-size:36px; font-weight:500; }
</style>${mark}<div><h1>Oxbourse</h1><p>Open-source crypto exchange</p></div>`;
}

async function apply(key) {
  const require = createRequire(join(ROOT, 'package.json'));
  const { chromium } = require('playwright-core');
  const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? 'chrome' });
  const page = await browser.newPage();
  const png = async (svg, size) => {
    await page.setViewportSize({ width: size, height: size });
    await page.setContent(
      `<style>body{margin:0}svg{display:block}</style>${svg.replace('<svg ', `<svg width="${size}" height="${size}" `)}`,
    );
    return page.screenshot({ omitBackground: true });
  };
  const write = (name, data) => writeFileSync(join(PUBLIC, name), data);

  const favicon = iconSvg(key, { scale: 0.88 });
  write('favicon.svg', favicon);
  const sizes = [16, 32, 48];
  const images = [];
  for (const size of sizes) images.push({ size, png: await png(favicon, size) });
  write('favicon.ico', ico(images));
  // iOS and maskable icons are full-bleed squares; the system cuts the shape.
  write('apple-touch-icon.png', await png(iconSvg(key, { scale: 0.72, radius: 0 }), 180));
  write('icon-192.png', await png(iconSvg(key), 192));
  write('icon-512.png', await png(iconSvg(key), 512));
  write('icon-maskable-512.png', await png(iconSvg(key, { scale: 0.6, radius: 0 }), 512));
  await page.setViewportSize({ width: 1200, height: 630 });
  await page.setContent(ogHtml(key));
  await page.evaluate(() => document.fonts.ready);
  write('og-image.png', await page.screenshot());
  await browser.close();

  await writeFormatted(
    MARK_VUE,
    `<template>
  <!-- Oxbourse mark "${OPTIONS[key].name}" (OXB-15.46): one colour, taken from the tile it sits in.
       Written by mockups/oxbourse/logo-oxb-15-46/build.mjs. -->
  <svg viewBox="0 0 32 32" aria-hidden="true">
${OPTIONS[key].body.map((line) => `    ${line.replace('/>', ' />')}`).join('\n')}
  </svg>
</template>
`,
  );
}

writeOptionFiles();
await writeFormatted(join(HERE, 'options.html'), optionsPage());
const at = process.argv.indexOf('--apply');
if (at > 0) {
  const key = process.argv[at + 1];
  if (!OPTIONS[key]) throw new Error(`--apply takes one of: ${Object.keys(OPTIONS).join(', ')}`);
  await apply(key);
}
