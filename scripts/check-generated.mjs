#!/usr/bin/env node
/**
 * ENG-545: generated output is never committed. Fails on a tracked file that `.gitignore` matches:
 * `apps/rust-api/openapi.yaml`, an Orval `__generated__` folder, the exported mail templates
 * (`component/mailer/templates/gen`), or anything else ignored that was added with `git add -f`. Untrack it with
 * `git rm --cached <path>`; `pnpm generate` rebuilds the generated files.
 *
 * Usage: node scripts/check-generated.mjs   (exits 1 on any finding)
 */
import { execFileSync } from 'node:child_process';

const tracked = execFileSync('git', ['ls-files', '--cached', '--ignored', '--exclude-standard', '-z'], {
  encoding: 'utf8',
})
  .split('\0')
  .filter(Boolean);

if (tracked.length) {
  console.error(
    `check-generated: ${tracked.length} tracked file(s) that .gitignore matches (ENG-545); untrack with git rm --cached\n${tracked.map((f) => `  ${f}`).join('\n')}`,
  );
  process.exit(1);
}
console.log('check-generated: ok');
