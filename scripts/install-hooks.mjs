// Runs as the root `prepare` script (pnpm install). Installs the git hooks of lefthook.yml (SEC-3).
// Without a .git entry (the Docker build context excludes .git) there is nothing to hook: exit 0.
// Fails closed: the generated hook script prints "Can't find lefthook in PATH" and lets the commit
// through when it cannot find the binary (a worktree, a Node that pnpm refuses), so the hooks are
// patched to call the repo's own `node_modules/.bin/lefthook` first and to exit 1 when none is found.
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';

if (!existsSync('.git')) process.exit(0);

// lefthook's generated hook scripts are POSIX shell and its binary shim is not runnable on Windows
// (native, not WSL): skip there instead of failing `pnpm install`.
if (process.platform === 'win32') {
  console.warn('install-hooks: skipped on win32; install the hooks from WSL or Git Bash');
  process.exit(0);
}

const bin = join(process.cwd(), 'node_modules', '.bin', 'lefthook');
if (!existsSync(bin)) {
  console.error('install-hooks: node_modules/.bin/lefthook is missing; run pnpm install');
  process.exit(1);
}
execFileSync(bin, ['install'], { stdio: 'inherit' });

const hooksDir = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-path', 'hooks'], {
  encoding: 'utf8',
}).trim();
const GAP = 'echo "Can\'t find lefthook in PATH"';
for (const name of readdirSync(hooksDir)) {
  const file = join(hooksDir, name);
  let text;
  try {
    text = readFileSync(file, 'utf8');
  } catch {
    continue;
  }
  if (!text.includes('call_lefthook()') || !text.includes(GAP)) continue;
  text = text
    .replace(
      'if test -n "$LEFTHOOK_BIN"',
      'if test -x "$(git rev-parse --show-toplevel)/node_modules/.bin/lefthook"\n  then\n    "$(git rev-parse --show-toplevel)/node_modules/.bin/lefthook" "$@"\n  elif test -n "$LEFTHOOK_BIN"',
    )
    .replace(GAP, `echo "Can't find lefthook: run pnpm install" >&2\n      exit 1`);
  writeFileSync(file, text);
}
