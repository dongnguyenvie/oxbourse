import { execFile } from 'node:child_process';
import { readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

const specsDir = fileURLToPath(new URL('./specs', import.meta.url));
const taskCli = fileURLToPath(new URL('../../packages/repo-skills/scripts/task.mjs', import.meta.url));

const MTIMES_ID = 'virtual:spec-mtimes';
const RESOLVED_MTIMES_ID = `\0${MTIMES_ID}`;

/** Every `.md` under specsDir, keyed by its posix path relative to specsDir. */
function collectMtimes(dir: string, out: Record<string, string> = {}): Record<string, string> {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) collectMtimes(full, out);
    else if (entry.name.toLowerCase().endsWith('.md')) {
      out[relative(specsDir, full).split(sep).join('/')] = statSync(full).mtime.toISOString();
    }
  }
  return out;
}

/**
 * Exposes each spec's last-modified time as a virtual module.
 *
 * `import.meta.glob` gives content but no filesystem metadata, and this app has
 * no server to ask at runtime — so timestamps are baked in at build time.
 *
 * Caveat inherited from the Nuxt version this replaced: on a fresh clone every
 * file carries the checkout time, so "Updated" reads as today until the file is
 * next edited.
 */
function specMtimes(): Plugin {
  return {
    name: 'spec-mtimes',

    resolveId(id) {
      return id === MTIMES_ID ? RESOLVED_MTIMES_ID : undefined;
    },

    load(id) {
      if (id !== RESOLVED_MTIMES_ID) return undefined;
      return `export const mtimes = ${JSON.stringify(collectMtimes(specsDir), null, 2)};`;
    },

    /** Without this the baked-in timestamps would go stale mid dev session. */
    handleHotUpdate({ file, server }) {
      if (!file.startsWith(specsDir) || !file.endsWith('.md')) return;
      const mod = server.moduleGraph.getModuleById(RESOLVED_MTIMES_ID);
      if (mod) server.moduleGraph.invalidateModule(mod);
    },
  };
}

/**
 * Dev-only endpoint behind the /tasks board's drag and drop: `POST /__tasks/status {id, status}`
 * runs `pnpm task status <id> <status>` (packages/repo-skills), so the board and the CLI share one
 * code path and the change lands in the phase file like any other. HMR then re-renders the board.
 * `vite build` has no server, so the built hub is read-only.
 */
function taskBoard(): Plugin {
  return {
    name: 'task-board',
    apply: 'serve',
    configureServer(server) {
      server.middlewares.use('/__tasks/status', (req, res) => {
        if (req.method !== 'POST') {
          res.statusCode = 405;
          res.end('POST only');
          return;
        }
        let body = '';
        req.on('data', (chunk: Buffer) => (body += chunk.toString()));
        req.on('end', () => {
          let id = '';
          let status = '';
          try {
            ({ id = '', status = '' } = JSON.parse(body) as { id?: string; status?: string });
          } catch {
            // falls through to the validation below
          }
          if (!/^[A-Za-z][A-Za-z0-9]*-\d+(\.\d+)?$/.test(id) || !/^[a-z-]+$/.test(status)) {
            res.statusCode = 400;
            res.end('expected {"id": "RB-12.1", "status": "done"}');
            return;
          }
          execFile(
            process.execPath,
            [taskCli, 'status', id, status, '--note', 'moved on the board'],
            (error, stdout, stderr) => {
              res.statusCode = error ? 422 : 200;
              res.setHeader('Content-Type', 'text/plain; charset=utf-8');
              res.end(error ? stderr || error.message : stdout);
            },
          );
        });
      });
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), specMtimes(), taskBoard()],
  server: { port: 3002 },
  preview: { port: 3002 },
  build: { outDir: 'dist' },
});
