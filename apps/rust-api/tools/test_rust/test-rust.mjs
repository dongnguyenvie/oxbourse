#!/usr/bin/env node
// Runs the Rust tests (ENG-607): with cargo-nextest when it is installed, then the doc tests, which
// nextest does not run; else plain `cargo test`.
//
//   pnpm test:rust                      the whole workspace, the short property-test count
//   pnpm test:rust -p oxb_mod_ledger    one crate (cargo's own flags)
//   pnpm test:rust:full                 the whole workspace, the full property-test count

import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../..', import.meta.url));
const args = process.argv.slice(2).filter((a) => a !== '--');
const full = args.includes('--full');
const rest = args.filter((a) => a !== '--full');
const scope = rest.some((a) => /^(-p|--package|--workspace)/.test(a)) ? rest : ['--workspace', ...rest];

// The counts of the full run; a value already in the environment wins.
const env = full ? { PROPTEST_CASES: '256', LEDGER_PROPTEST_CASES: '48', ...process.env } : process.env;

const cargo = (argv, stdio = 'inherit') => spawnSync('cargo', argv, { cwd: root, env, stdio }).status ?? 1;

let status;
if (cargo(['nextest', '--version'], 'ignore') === 0) {
  status = cargo(['nextest', 'run', '--no-fail-fast', ...scope]);
  const docs = cargo(['test', '--doc', '--no-fail-fast', ...scope]);
  status ||= docs;
} else {
  console.log('cargo-nextest is not installed (cargo install cargo-nextest --locked): running cargo test');
  status = cargo(['test', '--no-fail-fast', ...scope]);
}
process.exit(status);
