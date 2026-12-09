#!/usr/bin/env node
/**
 * Orval writes an enum declared inline in two places of the contract twice into the same model file
 * (`export type X = ...` repeated), which TypeScript rejects. Runs after generation (orval hook):
 * keeps the first declaration of each exported type per model file.
 */
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const dir = fileURLToPath(new URL('../src/core/api/__generated__/models/', import.meta.url));
for (const name of readdirSync(dir).filter((file) => file.endsWith('.ts'))) {
  const text = readFileSync(dir + name, 'utf8');
  const seen = new Set();
  const lines = text.split('\n').filter((line) => {
    const m = /^export type (\w+) =/.exec(line);
    if (!m) return true;
    if (seen.has(m[1])) return false;
    seen.add(m[1]);
    return true;
  });
  const next = lines.join('\n');
  if (next !== text) writeFileSync(dir + name, next);
}
