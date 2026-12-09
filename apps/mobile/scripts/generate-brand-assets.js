#!/usr/bin/env node
// Renders the app icon, Android adaptive icon and splash mark from the SVG sources in
// assets/brand/ into the PNGs app.json points at. Run after editing an SVG:
//   pnpm --filter mobile brand:assets
const path = require('node:path');
const sharp = require('sharp');

const root = path.join(__dirname, '..');
const SIZE = 1024;

const outputs = [
  { from: 'icon.svg', to: 'icon.png', flatten: '#7444C0' },
  { from: 'adaptive-icon.svg', to: 'adaptive-icon.png' },
  { from: 'adaptive-icon.svg', to: 'adaptive-icon-monochrome.png' },
  { from: 'splash-icon.svg', to: 'splash-icon.png' },
];

async function main() {
  for (const { from, to, flatten } of outputs) {
    let image = sharp(path.join(root, 'assets/brand', from), { density: 300 }).resize(SIZE, SIZE);
    // The iOS icon must not have an alpha channel.
    if (flatten) image = image.flatten({ background: flatten }).removeAlpha();
    await image.png().toFile(path.join(root, 'assets/images', to));
    console.log(`assets/images/${to}`);
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
