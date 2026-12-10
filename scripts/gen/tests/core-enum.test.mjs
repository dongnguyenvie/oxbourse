// ENG-512: `pnpm gen core:enum` keeps wire values exactly and derives valid member names.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { run } from '../index.mjs';
import { enumMember } from '../lib/names.mjs';

const roots = [];
after(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));

/** A repo with only the two files the target edits. */
function repo() {
  const root = mkdtempSync(join(tmpdir(), 'gen-enum-'));
  roots.push(root);
  mkdirSync(join(root, 'packages/core/src/enums'), { recursive: true });
  mkdirSync(join(root, 'apps/rust-api/crates/kernel/core/src'), { recursive: true });
  writeFileSync(join(root, 'packages/core/src/enums/index.ts'), '');
  writeFileSync(join(root, 'apps/rust-api/crates/kernel/core/src/enums.rs'), '//! Enums.\n');
  return root;
}

async function generate(values, root = repo()) {
  await run(['core:enum', 'SampleWindow', '--values', values, '--area', 'sample', '--no-format'], { root });
  return {
    ts: readFileSync(join(root, 'packages/core/src/enums/sample.enum.ts'), 'utf8'),
    rs: readFileSync(join(root, 'apps/rust-api/crates/kernel/core/src/enums.rs'), 'utf8'),
  };
}

test('member names are identifiers derived from the value', () => {
  const cases = {
    '7d': 'D7',
    '30d': 'D30',
    '1m': 'M1',
    '2fa': 'V2FA',
    all: 'ALL',
    winRate: 'WIN_RATE',
    fixed_amount: 'FIXED_AMOUNT',
    'support.read': 'SUPPORT_READ',
    'en-US': 'EN_US',
    ACTIVE: 'ACTIVE',
  };
  for (const [value, member] of Object.entries(cases)) assert.equal(enumMember(value), member, value);
});

test('wire values are written exactly, in TypeScript and in Rust', async () => {
  const { ts, rs } = await generate('7d,30d,all,winRate,fixed_amount,ACTIVE');
  for (const line of [
    "D7 = '7d',",
    "D30 = '30d',",
    "ALL = 'all',",
    "WIN_RATE = 'winRate',",
    "FIXED_AMOUNT = 'fixed_amount',",
    "ACTIVE = 'ACTIVE',",
  ])
    assert.ok(ts.includes(line), line);
  for (const [value, variant] of [
    ['7d', 'D7'],
    ['all', 'All'],
    ['winRate', 'WinRate'],
    ['fixed_amount', 'FixedAmount'],
    ['ACTIVE', 'Active'],
  ]) {
    assert.ok(rs.includes(`#[serde(rename = "${value}")]\n    ${variant},`), value);
    assert.ok(rs.includes(`SampleWindow::${variant} => "${value}",`), value);
  }
});

test('values that give one name, or cannot be written, are refused', async () => {
  for (const values of ['1m,1M', 'winRate,win_rate', 'a,a', "it's", 'two words', '-x', 'self']) {
    await assert.rejects(async () => generate(values), /--values/, values);
  }
});
