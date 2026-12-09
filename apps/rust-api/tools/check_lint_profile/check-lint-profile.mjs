#!/usr/bin/env node
// Lint and MSRV profile check for apps/rust-api (OSS-6, OSS-7, OSS-8). Reads Cargo.toml and
// lib.rs files only (no cargo, no build). Fails when:
//   - the workspace `rust-version` differs from the `rust-toolchain.toml` channel (OSS-8);
//   - a crate does not inherit `rust-version.workspace = true` (OSS-8);
//   - a library crate (kernel/*, infra/*, engines/*, modules/*_port) lacks `#![deny(missing_docs)]`
//     in its lib.rs (OSS-6);
//   - an engine, ledger or risk crate (crates/engines/*, crates/modules/ledger*, crates/modules/risk*,
//     crates/kernel/money) lacks the strict clippy profile (pedantic, float_arithmetic,
//     unwrap_used, expect_used, panic) (OSS-7).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const crates = join(root, 'crates');
const errors = [];

const dirs = (p) =>
  existsSync(p)
    ? readdirSync(p, { withFileTypes: true })
        .filter((d) => d.isDirectory())
        .map((d) => d.name)
    : [];

const toolchain = readFileSync(join(root, 'rust-toolchain.toml'), 'utf8').match(
  /^channel\s*=\s*"([^"]+)"/m,
)?.[1];
const wsToml = readFileSync(join(root, 'Cargo.toml'), 'utf8');
const msrv = wsToml.match(/^rust-version\s*=\s*"([^"]+)"/m)?.[1];
if (!msrv) errors.push('Cargo.toml: [workspace.package] rust-version is missing (OSS-8)');
else if (msrv !== toolchain)
  errors.push(`rust-version "${msrv}" differs from rust-toolchain.toml channel "${toolchain}" (OSS-8)`);

const STRICT = ['pedantic', 'float_arithmetic', 'unwrap_used', 'expect_used', 'panic'];
const found = [];
for (const group of dirs(crates)) {
  if (group === 'app') found.push({ group, name: '', dir: join(crates, group) });
  else
    for (const name of dirs(join(crates, group))) found.push({ group, name, dir: join(crates, group, name) });
}

for (const c of found) {
  const id = c.name ? `${c.group}/${c.name}` : c.group;
  const toml = join(c.dir, 'Cargo.toml');
  if (!existsSync(toml)) continue;
  const text = readFileSync(toml, 'utf8');
  if (!/^rust-version\.workspace\s*=\s*true/m.test(text))
    errors.push(`${id}: Cargo.toml needs rust-version.workspace = true (OSS-8)`);

  const lib = join(c.dir, 'src/lib.rs');
  const isLibrary =
    ['kernel', 'infra', 'engines'].includes(c.group) || (c.group === 'modules' && c.name.endsWith('_port'));
  if (isLibrary && existsSync(lib) && !/^#!\[deny\(missing_docs\)\]/m.test(readFileSync(lib, 'utf8'))) {
    errors.push(`${id}: src/lib.rs needs #![deny(missing_docs)] (OSS-6)`);
  }

  const strict =
    c.group === 'engines' ||
    (c.group === 'modules' && /^(ledger|risk)/.test(c.name)) ||
    (c.group === 'kernel' && c.name === 'money');
  if (strict) {
    const lints = text.split(/^\[lints\.clippy\]\s*$/m)[1]?.split(/^\[/m)[0] ?? '';
    for (const l of STRICT) {
      if (!new RegExp(`^${l}\\s*=`, 'm').test(lints)) errors.push(`${id}: [lints.clippy] needs ${l} (OSS-7)`);
    }
  }
}

if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
console.log(`check-lint-profile: ${found.length} crates ok (MSRV ${msrv})`);
