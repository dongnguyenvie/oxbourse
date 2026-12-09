import { defineConfig } from 'tsup';

/**
 * CJS+ESM build of `dist/`, which `scripts/export-templates.mjs` renders into the Rust mailer's
 * templates and the other packages import. `packages/email` stays ESM/TSX source for the preview
 * server and the `react-email` CLI — only the compiled `dist/` is a public contract.
 *
 * React and the render/components packages are external: they must resolve
 * to the consumer's own copy (peer-style), not be bundled twice.
 */
export default defineConfig({
  entry: ['src/index.ts'],
  format: ['cjs', 'esm'],
  dts: true,
  outDir: 'dist',
  clean: true,
  target: 'node20',
  external: ['react', 'react-dom', '@react-email/components', '@react-email/render'],
});
