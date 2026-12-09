// Runs as the root `prepare` script (pnpm install). Installs the git hooks of lefthook.yml (SEC-3).
// Without a .git entry (the Docker build context excludes .git) there is nothing to hook: exit 0.
import { existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

if (!existsSync('.git')) process.exit(0);

execFileSync('lefthook', ['install'], { stdio: 'inherit' });
