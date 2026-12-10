#!/usr/bin/env node
// Enum and shared-constant check (ENG-596; RB-1.17). The Rust API mirrors packages/core:
//   - every enum of packages/core/src/enums/*.enum.ts exists in crates/kernel/core/src/enums.rs with
//     the same set of values, and Rust has no enum core lacks;
//   - every error code of crates/kernel/core/src/codes.rs is a value of ErrorCode in
//     packages/core/src/constants/error-code.constant.ts.
// Shared constants and limits (`*_LIMITS` of packages/core/src/constants) have no Rust copy yet;
// a module that copies one adds it to LIMITS below with its Rust path and the check compares it.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../../..');
const core = join(root, 'packages/core/src');
const rustCore = join(root, 'apps/rust-api/crates/kernel/core/src');

// CPY-5, CPY-6, CPY-15: the copy trading limits the web checks too.
const COPY_LIMITS = [
  ['COPY_MAX_LEVERAGE', 'domain/copy_wallet.rs', 'MAX_LEVERAGE'],
  ['COPY_MAX_TAKE_PROFIT_BPS', 'domain/copy_wallet.rs', 'MAX_TAKE_PROFIT_BPS'],
  ['COPY_MAX_LOSS_BPS', 'domain/copy_wallet.rs', 'MAX_LOSS_BPS'],
  ['LEAD_NICKNAME_MIN', 'domain/mod.rs', 'NICKNAME_MIN'],
  ['LEAD_NICKNAME_MAX', 'domain/mod.rs', 'NICKNAME_MAX'],
  ['LEAD_BIO_MAX', 'domain/mod.rs', 'BIO_MAX'],
  ['LEAD_MIN_ACCOUNT_AGE_DAYS', 'domain/mod.rs', 'LEAD_MIN_ACCOUNT_AGE_DAYS'],
  ['LEAD_MIN_CLOSED_TRADES', 'domain/mod.rs', 'LEAD_MIN_CLOSED_TRADES'],
  ['LEAD_MIN_BALANCE', 'domain/mod.rs', 'LEAD_MIN_BALANCE'],
].map(([tsConst, file, rustConst]) => ({
  name: tsConst,
  tsFile: 'packages/core/src/constants/copy.constant.ts',
  tsConst,
  rustFile: `apps/rust-api/crates/modules/copytrading/src/${file}`,
  rustConst,
}));

// { name, tsFile, tsConst, rustFile, rustConst }: a shared limit copied into Rust.
const LIMITS = [
  {
    name: 'FAUCET_RATE_LIMIT',
    tsFile: 'packages/core/src/constants/faucet.constant.ts',
    tsConst: 'FAUCET_RATE_LIMIT',
    rustFile: 'apps/rust-api/crates/modules/faucet/src/domain/mod.rs',
    rustConst: 'FAUCET_RATE_LIMIT',
  },
  {
    name: 'FAUCET_RATE_WINDOW_S',
    tsFile: 'packages/core/src/constants/faucet.constant.ts',
    tsConst: 'FAUCET_RATE_WINDOW_S',
    rustFile: 'apps/rust-api/crates/modules/faucet/src/domain/mod.rs',
    rustConst: 'FAUCET_RATE_WINDOW_S',
  },
  ...COPY_LIMITS,
  // ACC-198: the member password bounds the web checks too.
  ...['MEMBER_PASSWORD_MIN_LENGTH', 'MEMBER_PASSWORD_MAX_LENGTH'].map((name) => ({
    name,
    tsFile: 'packages/core/src/constants/auth.constant.ts',
    tsConst: name,
    rustFile: 'apps/rust-api/crates/modules/auth/src/domain/mod.rs',
    rustConst: name,
  })),
];

const failures = [];
const fail = (m) => failures.push(m);
const sorted = (a) => [...a].sort();

// ---- TypeScript source
const tsEnum = /export enum (\w+) \{([\s\S]*?)\n\}/g;
const tsMember = /^\s*(\w+)\s*=\s*('[^']*'|\d+|\w+\.\w+)\s*,?\s*(?:\/\/.*)?$/gm;
const refs = new Map();
const coreEnums = new Map();
const enumDir = join(core, 'enums');
const enumTexts = readdirSync(enumDir)
  .filter((f) => f.endsWith('.enum.ts'))
  .map((f) => readFileSync(join(enumDir, f), 'utf8'));
for (const text of enumTexts) {
  for (const [, name, body] of text.matchAll(tsEnum)) {
    for (const [, m, v] of body.matchAll(tsMember)) {
      if (v.startsWith("'")) refs.set(`${name}.${m}`, v.slice(1, -1));
    }
  }
}
for (const text of enumTexts) {
  for (const [, name, body] of text.matchAll(tsEnum)) {
    const values = [];
    for (const [, , v] of body.matchAll(tsMember)) {
      values.push(v.startsWith("'") ? v.slice(1, -1) : (refs.get(v) ?? v));
    }
    coreEnums.set(name, sorted(values));
  }
}

// ---- Rust source
const rustEnums = new Map();
const enumsRs = readFileSync(join(rustCore, 'enums.rs'), 'utf8');
for (const [, name, body] of enumsRs.matchAll(/pub enum (\w+) \{([\s\S]*?)\n\}/g)) {
  const values = [...body.matchAll(/#\[serde\(rename = "([^"]*)"\)\]|^\s*\w+ = (\d+),/gm)].map(
    (m) => m[1] ?? m[2],
  );
  rustEnums.set(name, sorted(values));
}
for (const [name, want] of coreEnums) {
  const got = rustEnums.get(name);
  if (!got) fail(`enums.rs: enum ${name} of packages/core is not mirrored`);
  else if (JSON.stringify(got) !== JSON.stringify(want)) {
    fail(`enums.rs: ${name} values differ\n  Rust: ${got.join(', ')}\n  core: ${want.join(', ')}`);
  }
}
for (const name of rustEnums.keys()) {
  if (!coreEnums.has(name)) fail(`enums.rs: ${name} is not an enum of packages/core`);
}

// ---- Error codes
const ecText = readFileSync(join(core, 'constants/error-code.constant.ts'), 'utf8');
const block = ecText.match(/export const ErrorCode = \{([\s\S]*?)\n\} as const/);
if (!block) fail('ErrorCode not found in error-code.constant.ts');
const coreCodes = new Set([...(block?.[1] ?? '').matchAll(/^\s*\w+:\s*'(\w+)'/gm)].map((m) => m[1]));
const codesRs = readFileSync(join(rustCore, 'codes.rs'), 'utf8');
const rustCodes = [...codesRs.matchAll(/^pub const (\w+): &str = "(\w+)";/gm)];
for (const [, id, code] of rustCodes) {
  if (id !== code) fail(`codes.rs: ${id} = "${code}" (a code's constant is named by its value)`);
  if (!coreCodes.has(code)) {
    fail(`codes.rs: ${id} = "${code}" is not in ErrorCode (packages/core error-code.constant.ts)`);
  }
}

// ---- Shared constants and limits
for (const l of LIMITS) {
  const ts = readFileSync(join(root, l.tsFile), 'utf8');
  const rs = readFileSync(join(root, l.rustFile), 'utf8');
  const a = ts.match(new RegExp(`\\b${l.tsConst}\\s*=\\s*([^;]+);`))?.[1];
  const b = rs.match(new RegExp(`const ${l.rustConst}\\b[^=]*=\\s*([^;]+);`))?.[1];
  if (a === undefined || b === undefined) fail(`${l.name}: constant not found`);
  else if (Number(a.replace(/_/g, '')) !== Number(b.replace(/_/g, ''))) {
    fail(`${l.name}: core ${a.trim()}, Rust ${b.trim()}`);
  }
}

if (failures.length) {
  console.error(`check:enums: ${failures.length} difference(s) from packages/core`);
  for (const f of failures) console.error(`- ${f}`);
  process.exit(1);
}
console.log(
  `check:enums: ${coreEnums.size} enum(s) and ${rustCodes.length} error code(s) match packages/core`,
);
