import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { GenError } from './names.mjs';

/** Prettier does not parse these (Go goes through gofmt); everything else goes through Prettier. */
const UNFORMATTED = /\.(go|rs|toml|sql|md|gitkeep)$|\/\.gitkeep$/;

/**
 * Every change of one `pnpm gen` run, held in memory until `commit()`: a dry run (`--dry`) prints
 * the plan and touches nothing, and a run that fails half-way writes nothing.
 * Paths are relative to the repo root. An existing file is never overwritten (ENG-511): `create`
 * keeps it and warns, `edit` changes it only through an idempotent transform.
 */
export class Plan {
  constructor(root, { dry = false, format = true } = {}) {
    this.root = root;
    this.dry = dry;
    this.format = format;
    /** rel → { content, created } */
    this.pending = new Map();
    this.warnings = [];
    this.notes = [];
  }

  abs(rel) {
    return join(this.root, rel);
  }

  exists(rel) {
    const p = this.pending.get(rel);
    return p ? !p.deleted : existsSync(this.abs(rel));
  }

  read(rel) {
    const p = this.pending.get(rel);
    if (p) return p.content;
    if (!existsSync(this.abs(rel))) throw new GenError(`${rel} not found`);
    return readFileSync(this.abs(rel), 'utf8');
  }

  /** Writes a new file; an existing one is kept as it is (returns false). */
  create(rel, content) {
    if (this.exists(rel)) {
      this.warnings.push(`kept existing ${rel}`);
      return false;
    }
    this.pending.set(rel, { content, created: true });
    return true;
  }

  /** Like `create`, but an existing file is an error: the main file of a target. */
  createNew(rel, content) {
    if (this.exists(rel)) throw new GenError(`${rel} already exists; nothing written`);
    return this.create(rel, content);
  }

  /**
   * Applies `transform(text) → text` to an existing file. The transform must be idempotent:
   * returning the text unchanged means "already there" and records nothing.
   */
  edit(rel, transform) {
    const before = this.read(rel);
    const after = transform(before);
    if (after === before) return false;
    const p = this.pending.get(rel);
    this.pending.set(rel, { content: after, created: p?.created ?? false });
    return true;
  }

  /** Deletes a placeholder (a `.gitkeep` once its folder has a real file). Nothing else is removed. */
  remove(rel) {
    if (!rel.endsWith('/.gitkeep')) throw new GenError(`refusing to delete ${rel}`);
    if (this.exists(rel)) this.pending.set(rel, { deleted: true });
  }

  warn(message) {
    this.warnings.push(message);
  }

  /** A follow-up step printed after the file list (`pnpm --filter api db:migrate …`). */
  next(message) {
    if (!this.notes.includes(message)) this.notes.push(message);
  }

  commit() {
    const created = [];
    const modified = [];
    const removed = [];
    for (const [rel, { content, created: isNew, deleted }] of this.pending) {
      if (deleted) {
        removed.push(rel);
        if (!this.dry && existsSync(this.abs(rel))) rmSync(this.abs(rel));
        continue;
      }
      (isNew ? created : modified).push(rel);
      if (this.dry) continue;
      mkdirSync(dirname(this.abs(rel)), { recursive: true });
      writeFileSync(this.abs(rel), content);
    }
    if (!this.dry && this.format) {
      this.prettier([...created, ...modified]);
      this.gofmt([...created, ...modified]);
      this.rustfmt([...created, ...modified]);
    }
    const tag = this.dry ? ' (dry run)' : '';
    for (const f of created) console.log(`created${tag}:  ${f}`);
    for (const f of modified) console.log(`modified${tag}: ${f}`);
    for (const f of removed) console.log(`removed${tag}:  ${f}`);
    for (const w of this.warnings) console.warn(`warning: ${w}`);
    if (this.notes.length) {
      console.log('\nnext:');
      for (const n of this.notes) console.log(`  - ${n}`);
    }
    return { created, modified };
  }

  /** `gofmt -w` on the Go files (alignment, import order inside each group). */
  gofmt(files) {
    const targets = files.filter((f) => f.endsWith('.go'));
    if (!targets.length) return;
    const res = spawnSync('gofmt', ['-w', ...targets], {
      cwd: this.root,
      stdio: ['ignore', 'ignore', 'pipe'],
      encoding: 'utf8',
    });
    if (res.error) this.warnings.push('gofmt not found: run `pnpm --filter api format` before committing');
    else if (res.status !== 0)
      this.warnings.push(
        `gofmt failed (${res.stderr.trim().split('\n')[0]}); the generated Go does not parse`,
      );
  }

  /** `rustfmt` on the Rust files (the layout `cargo fmt --check` wants, `mod` and `use` order included). */
  rustfmt(files) {
    const targets = files.filter((f) => f.endsWith('.rs'));
    if (!targets.length) return;
    const res = spawnSync('rustfmt', ['--edition', '2024', ...targets], {
      cwd: this.root,
      stdio: ['ignore', 'ignore', 'pipe'],
      encoding: 'utf8',
    });
    if (res.error)
      this.warnings.push('rustfmt not found: run `pnpm --filter rust-api format` before committing');
    else if (res.status !== 0)
      this.warnings.push(
        `rustfmt failed (${res.stderr.trim().split('\n')[0]}); the generated Rust does not parse`,
      );
  }

  prettier(files) {
    const targets = files.filter((f) => !UNFORMATTED.test(f));
    if (!targets.length) return;
    // Run Prettier's JS entry with this Node: `.bin/prettier` is a `.cmd` shim on Windows, which spawn cannot start without a shell (ENG-556).
    const bin = join(this.root, 'node_modules', 'prettier', 'bin', 'prettier.cjs');
    if (!existsSync(bin)) {
      this.warnings.push('prettier not installed: run `pnpm format` before committing');
      return;
    }
    const res = spawnSync(process.execPath, [bin, '--write', '--log-level', 'warn', ...targets], {
      cwd: this.root,
      stdio: ['ignore', 'ignore', 'pipe'],
      encoding: 'utf8',
    });
    if (res.status !== 0)
      this.warnings.push(`prettier failed (${res.stderr.trim().split('\n')[0]}); run \`pnpm format\``);
  }
}
