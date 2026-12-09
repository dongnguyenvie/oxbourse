#!/usr/bin/env node
/**
 * `pnpm gen:check` (ENG-516): proves every `pnpm gen` target still writes code that passes the gates.
 *
 * 1. Makes a throwaway git worktree of HEAD in the OS temp dir and copies the working tree's
 *    uncommitted changes into it (tracked diffs and untracked files), so the check covers the
 *    templates as they are now. Your checkout is never written to.
 * 2. Installs and generates there (`pnpm install --frozen-lockfile --prefer-offline`, `pnpm generate`).
 * 3. Generates one sample of every target (Rust module `rsamples` with operations, jobs, events and a
 *    component, enum `SampleKind`, hooks and composables over the sample operations, …), reruns each
 *    to show it adds nothing twice, regenerates `apps/rust-api/openapi.yaml` and both Orval clients,
 *    and has a screen call the sample hooks.
 * 4. Runs the gates the samples touch (the Rust ones: fmt, clippy, check:structure, openapi), then removes the worktree (`--keep` leaves it for a look).
 *
 * It takes minutes, so it is not part of `typecheck:all`: run it after changing a generator
 * template, a structure gate or a rule a template follows (ENG-516).
 */
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const keep = process.argv.includes('--keep');

/** One sample per target, in dependency order (the Rust operations exist before the client hooks). */
const SAMPLES = [
  ['core:enum', 'SampleKind', '--values', 'ALPHA,BETA', '--area', 'sample'],
  ['web:feature', 'samples'],
  ['web:page', 'app/samples', '--layout', 'app', '--feature', 'samples'],
  ['web:admin-page', 'samples', '--permission', 'SUPPORT_READ', '--icon', 'FileText'],
  ['mobile:feature', 'samples'],
  ['mobile:screen', 'samples'],
  ['mobile:screen', 'samples/[sampleId]'],
];
/**
 * Rust targets (RB-1.18): a module with every kind of operation, both kinds of job, an event heard in
 * the same and in another module, a component with two drivers. Generated into the temp copy, then
 * `cargo fmt --check`, clippy, check:structure and the offline openapi build run over them.
 */
const RUST_SAMPLES = [
  ['rust:module', 'rsamples'],
  ['rust:module', 'rsamplenotes'],
  ['rust:operation', 'rsamples', 'createRsample', 'post', '/rsamples'],
  ['rust:operation', 'rsamples', 'rsample', 'get', '/rsamples/{id}'],
  ['rust:operation', 'rsamples', 'updateRsample', 'patch', '/rsamples/{id}'],
  ['rust:operation', 'rsamples', 'rsampleSettings', 'get', '/rsample-settings'],
  ['rust:operation', 'rsamples', 'adminRsample', 'get', '/admin/rsamples/{id}'],
  ['rust:job', 'rsamples', 'nightly-recount', '--cron', '0 3 * * *'],
  ['rust:job', 'rsamples', 'send-digest'],
  ['rust:event', 'rsamples', 'rsampleCreated', '--listen', 'rsamples'],
  ['rust:event', 'rsamples', 'rsampleArchived', '--listen', 'rsamplenotes'],
  ['rust:component', 'rsamplesearch', 'memory'],
  ['rust:component', 'rsamplesearch', 'redis'],
];
/** Rust refusals: a staff operation outside /admin, a bad method. */
const RUST_REFUSED = [
  [['rust:operation', 'rsamples', 'adminOther', 'get', '/rsamples/other'], /\/admin/],
  [['rust:operation', 'rsamples', 'badMethod', 'fetch', '/rsamples/bad'], /method is one of/],
];
/**
 * Hooks and composables over the sample operations (need `apps/rust-api/openapi.yaml` with the `rsamples` operations): read,
 * one-shot read, page, write, none; the admin console's page and read. They add the `rsamples` /
 * `admin-rsamples` tags to both `orval.config.ts`.
 */
const HOOK_SAMPLES = [
  ['mobile:hook', 'samples', 'use-sample-detail', '--operation', 'rsample'],
  ['mobile:hook', 'samples', 'use-create-sample', '--operation', 'createRsample'],
  ['mobile:hook', 'samples', 'use-sample-draft'],
  ['web:composable', 'samples', 'use-sample', '--operation', 'rsample'],
  ['web:composable', 'samples', 'use-sample-lookup', '--operation', 'rsample', '--get'],
  ['web:composable', 'samples', 'use-sample-settings', '--operation', 'rsampleSettings'],
  ['web:composable', 'samples', 'use-create-sample', '--operation', 'createRsample', '--export'],
  ['web:composable', 'samples', 'use-sample-draft'],
  ['web:composable', 'admin-samples', 'use-admin-sample', '--operation', 'adminRsample'],
];
/** Dry runs whose plan must name a file: what cannot be written without failing a gate. */
const DRY_SAMPLES = [
  // A mobile barrel entry: knip would fail on it, since only another feature may import it.
  [['mobile:hook', 'samples', 'use-sample-export', '--export'], /modified \(dry run\): .*samples\/index\.ts/],
];
/** Refusals: a staff operation in a member feature, a member operation in the admin console. */
const REFUSED = [
  [['web:composable', 'samples', 'use-wrong', '--operation', 'adminRsample'], /staff operation/],
  [['web:composable', 'admin-samples', 'use-wrong', '--operation', 'rsample'], /member operation/],
  [['mobile:hook', 'samples', 'use-wrong', '--operation', 'adminRsample'], /staff operation/],
];
/** Files the samples must have written (beyond what the gates already compile). */
const EXPECTED_FILES = [
  'apps/rust-api/crates/modules/rsamples/src/app/send_digest_job.rs',
  'apps/rust-api/crates/modules/rsamples_port/src/lib.rs',
  'apps/rust-api/crates/modules/rsamplenotes/src/app/on_rsample_archived.rs',
  'apps/rust-api/crates/infra/rsamplesearch/src/contract.rs',
  'apps/rust-api/crates/infra/rsamplesearch/src/redis.rs',
];
/** The mobile hooks a screen calls, so knip (`lint:unused`) sees them used, as an author would. */
const MOBILE_HOOK_USE = {
  file: 'apps/mobile/src/features/samples/screens/samples-screen.tsx',
  imports: [
    "import { useCreateSample } from '../hooks/use-create-sample';",
    "import { useSampleDetail } from '../hooks/use-sample-detail';",
    "import { useSampleDraft } from '../hooks/use-sample-draft';",
  ],
  calls: ["  void [useSampleDetail('sample'), useCreateSample(), useSampleDraft()];"],
};

const RUST = ['pnpm', '--filter', 'rust-api'];
const GATES = [
  ['names', 'pnpm', 'lint:names'],
  ['format', 'pnpm', 'format:check'],
  ['web structure', 'pnpm', 'check:web-structure'],
  ['web api layer', 'pnpm', 'check:api:web'],
  ['mobile api layer', 'pnpm', '--filter', 'mobile', 'check:api'],
  ['i18n (web + mobile)', 'pnpm', 'check:i18n'],
  ['web typecheck', 'pnpm', '--filter', 'web', 'check-types'],
  ['mobile structure', 'pnpm', '--filter', 'mobile', 'check:structure'],
  ['mobile unused', 'pnpm', '--filter', 'mobile', 'lint:unused'],
  ['mobile typecheck', 'pnpm', '--filter', 'mobile', 'typecheck'],
  ['rust format', ...RUST, 'format:check'],
  ['rust typecheck', ...RUST, 'typecheck'],
  ['rust lint', ...RUST, 'lint'],
  ['rust structure', ...RUST, 'check:structure'],
  ['rust openapi with the samples', ...RUST, 'openapi'],
  ['rust schema names', ...RUST, 'check:schema-names'],
  ['rust enums', ...RUST, 'check:enums'],
  ['rust user data', ...RUST, 'check:user-data'],
  ['rust migrations', ...RUST, 'check:migrations'],
];

const results = [];
const t0 = Date.now();
const secs = (since) => `${((Date.now() - since) / 1000).toFixed(0)}s`;

/** On Windows `pnpm` is a `.cmd` shim that only starts through a shell (ENG-556); `node` and `git` are real executables. */
const needsShell = (cmd) => process.platform === 'win32' && cmd === 'pnpm';

function sh(cwd, cmd, args, { input } = {}) {
  return spawnSync(cmd, args, {
    shell: needsShell(cmd),
    cwd,
    encoding: 'utf8',
    input,
    maxBuffer: 256 * 1024 * 1024,
    env: process.env,
  });
}

/** Runs a step, prints ✓ / ✗ with its time, and keeps the output tail of a failure. */
function step(label, cwd, cmd, args, { record = true } = {}) {
  const start = Date.now();
  const tty = process.stdout.isTTY;
  if (tty) process.stdout.write(`  … ${label}`);
  const res = sh(cwd, cmd, args);
  const ok = res.status === 0;
  process.stdout.write(`${tty ? '\r\x1b[K' : ''}  ${ok ? '✓' : '✗'} ${label} (${secs(start)})\n`);
  if (!ok) {
    const tail = `${res.stdout ?? ''}${res.stderr ?? ''}`.trim().split('\n').slice(-25).join('\n');
    console.log(tail.replace(/^/gm, '      '));
  }
  if (record) results.push({ label, ok });
  return { ok, out: `${res.stdout ?? ''}${res.stderr ?? ''}` };
}

function git(args, opts) {
  const res = sh(REPO_ROOT, 'git', args, opts);
  if (res.status !== 0) throw new Error(`git ${args.join(' ')}: ${res.stderr.trim()}`);
  return res.stdout;
}

const dir = mkdtempSync(join(tmpdir(), 'hf-gen-check-'));
let added = false;
function cleanup() {
  if (!added) return rmSync(dir, { recursive: true, force: true });
  if (keep)
    return console.log(`\nkept the worktree: ${dir}\nremove it with: git worktree remove --force ${dir}`);
  sh(REPO_ROOT, 'git', ['worktree', 'remove', '--force', dir]);
  rmSync(dir, { recursive: true, force: true });
  sh(REPO_ROOT, 'git', ['worktree', 'prune']);
  console.log(`\ncleanup: removed the worktree ${dir}`);
}
process.on('SIGINT', () => {
  cleanup();
  process.exit(130);
});

try {
  console.log(`gen:check: throwaway worktree ${dir}`);
  git(['worktree', 'add', '--detach', '--quiet', dir, 'HEAD']);
  added = true;

  // Uncommitted state: tracked changes as a binary diff, untracked (not ignored) files copied.
  const diff = git(['diff', 'HEAD', '--binary']);
  if (diff.trim()) {
    const res = sh(dir, 'git', ['apply', '--whitespace=nowarn', '-'], { input: diff });
    if (res.status !== 0) throw new Error(`could not apply the working-tree diff: ${res.stderr.trim()}`);
  }
  const untracked = git(['ls-files', '--others', '--exclude-standard', '-z']).split('\0').filter(Boolean);
  for (const rel of untracked) {
    mkdirSync(dirname(join(dir, rel)), { recursive: true });
    copyFileSync(join(REPO_ROOT, rel), join(dir, rel));
  }
  console.log(
    `  copied the working tree's changes (${diff.trim() ? 'tracked diff, ' : ''}${untracked.length} untracked files)`,
  );

  console.log('\nsetup');
  const setup = [
    ['install', 'pnpm', ['install', '--frozen-lockfile', '--prefer-offline', '--reporter=silent']],
    ['pnpm generate', 'pnpm', ['generate']],
  ];
  for (const [label, cmd, args] of setup)
    if (!step(label, dir, cmd, args, { record: false }).ok) throw new Error(`setup failed: ${label}`);

  console.log('\ngenerate (one sample per target)');
  const gen = (args) => step(`gen ${args.join(' ')}`, dir, 'node', ['scripts/gen/index.mjs', ...args]);
  // ENG-511: a second run of each sample changes nothing. It runs right after its batch, as an author
  // would rerun a target; a refusal ("already exists") is fine, a crash or any written file is not.
  const rerun = (batch) => {
    const start = Date.now();
    const before = results.filter((r) => !r.ok).length;
    for (const args of batch) {
      const res = sh(dir, 'node', ['scripts/gen/index.mjs', ...args]);
      const out = `${res.stdout ?? ''}${res.stderr ?? ''}`;
      const changed = /^(created|modified|removed)/m.test(out);
      const ok = !changed && (res.status === 0 || (res.status === 1 && /^gen: /m.test(out)));
      results.push({ label: `idempotent: gen ${args.join(' ')}`, ok });
      if (!ok) {
        console.log(`  ✗ rerun gen ${args.join(' ')} changed something or crashed`);
        console.log(out.trim().replace(/^/gm, '      '));
      }
    }
    const failed = results.filter((r) => !r.ok).length - before;
    console.log(
      `  ${failed ? '✗' : '✓'} rerun of ${batch.length} samples: ${failed ? `${failed} changed something` : 'nothing changed'} (${secs(start)})`,
    );
  };
  for (const args of SAMPLES) gen(args);
  rerun(SAMPLES);
  for (const args of RUST_SAMPLES) gen(args);
  rerun(RUST_SAMPLES);
  // The clients read the Rust contract (RB-2.1): the hooks need the sample operations in it.
  for (const [label, cmd, args] of [
    ['build @repo/core (SampleKind)', 'pnpm', ['--filter', '@repo/core', 'build']],
    ['openapi.yaml with the sample operations', 'pnpm', ['--filter', 'rust-api', 'openapi']],
  ])
    step(label, dir, cmd, args);
  for (const args of HOOK_SAMPLES) gen(args);
  rerun(HOOK_SAMPLES);
  for (const [args, expected] of RUST_REFUSED) {
    const res = sh(dir, 'node', ['scripts/gen/index.mjs', ...args]);
    const ok = res.status === 1 && expected.test(res.stderr);
    results.push({ label: `refused: gen ${args.join(' ')}`, ok });
    console.log(`  ${ok ? '✓' : '✗'} refused gen ${args.join(' ')}`);
    if (!ok) console.log(`${res.stdout}${res.stderr}`.trim().replace(/^/gm, '      '));
  }
  for (const [args, expected] of DRY_SAMPLES) {
    const res = sh(dir, 'node', ['scripts/gen/index.mjs', ...args, '--dry']);
    const ok = res.status === 0 && expected.test(res.stdout);
    results.push({ label: `dry: gen ${args.join(' ')}`, ok });
    console.log(`  ${ok ? '✓' : '✗'} dry gen ${args.join(' ')}`);
    if (!ok) console.log(`${res.stdout}${res.stderr}`.trim().replace(/^/gm, '      '));
  }
  for (const [args, expected] of REFUSED) {
    const res = sh(dir, 'node', ['scripts/gen/index.mjs', ...args]);
    const ok = res.status === 1 && expected.test(res.stderr);
    results.push({ label: `refused: gen ${args.join(' ')}`, ok });
    console.log(`  ${ok ? '✓' : '✗'} refused gen ${args.join(' ')}`);
    if (!ok) console.log(`${res.stdout}${res.stderr}`.trim().replace(/^/gm, '      '));
  }
  for (const rel of EXPECTED_FILES) {
    const ok = existsSync(join(dir, rel));
    results.push({ label: `written: ${rel}`, ok });
    if (!ok) console.log(`  ✗ ${rel} was not written`);
  }
  step('web api:generate (samples, admin-samples tags)', dir, 'pnpm', ['--filter', 'web', 'api:generate']);
  step('mobile api:generate (samples tag)', dir, 'pnpm', ['--filter', 'mobile', 'api:generate']);

  // The author's next step: a screen calls the hooks (knip fails on an unused file or export).
  const screen = join(dir, MOBILE_HOOK_USE.file);
  const text = readFileSync(screen, 'utf8');
  const lastImport = text.lastIndexOf('\nimport ');
  const importEnd = text.indexOf('\n', lastImport + 1);
  const withImports = `${text.slice(0, importEnd + 1)}${MOBILE_HOOK_USE.imports.join('\n')}\n${text.slice(importEnd + 1)}`;
  const anchor = '  const { t } = useTranslation();\n';
  if (!withImports.includes(anchor)) throw new Error(`no "${anchor.trim()}" in ${MOBILE_HOOK_USE.file}`);
  writeFileSync(screen, withImports.replace(anchor, `${anchor}${MOBILE_HOOK_USE.calls.join('\n')}\n`));
  step('use the sample hooks in SamplesScreen', dir, process.execPath, [
    join(dir, 'node_modules', 'prettier', 'bin', 'prettier.cjs'),
    '--write',
    '--log-level',
    'warn',
    MOBILE_HOOK_USE.file,
  ]);

  console.log('\ngates');
  for (const [label, cmd, ...args] of GATES) step(label, dir, cmd, args);
} catch (error) {
  results.push({ label: String(error.message ?? error), ok: false });
  console.error(`\n✗ ${error.message ?? error}`);
} finally {
  cleanup();
}

const failed = results.filter((r) => !r.ok);
console.log(
  `\ngen:check ${failed.length ? 'FAILED' : 'passed'}: ${results.length - failed.length}/${results.length} steps in ${secs(t0)}` +
    (failed.length ? `\n  failed: ${failed.map((f) => f.label).join(', ')}` : ''),
);
process.exit(failed.length ? 1 : 0);
