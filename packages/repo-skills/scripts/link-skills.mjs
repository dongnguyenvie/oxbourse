#!/usr/bin/env node
/**
 * Link packages/repo-skills/skills/* into the folders agents read skills from (README.md).
 * `.claude/` and `.agents/` are gitignored, so each clone or worktree runs this once
 * (`pnpm skills:link`; `pnpm run setup` does it too) and again when a skill is added.
 */
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readlinkSync,
  symlinkSync,
  unlinkSync,
} from 'node:fs';
import { join, relative, resolve, sep } from 'node:path';
import { REPO_ROOT } from './lib/tasks.mjs';

const SKILLS = join(REPO_ROOT, 'packages/repo-skills/skills');
const TARGETS = ['.claude/skills', '.agents/skills'];

const names = readdirSync(SKILLS, { withFileTypes: true })
  .filter((e) => e.isDirectory() && existsSync(join(SKILLS, e.name, 'SKILL.md')))
  .map((e) => e.name);

for (const target of TARGETS) {
  const dir = join(REPO_ROOT, target);
  mkdirSync(dir, { recursive: true });

  // Drop links to skills that no longer exist here.
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    if (!lstatSync(path).isSymbolicLink()) continue;
    const to = resolve(dir, readlinkSync(path));
    if (to.startsWith(SKILLS + sep) && !existsSync(to)) {
      unlinkSync(path);
      console.log(`- ${target}/${entry}`);
    }
  }

  for (const name of names) {
    const link = join(dir, name);
    const to = relative(dir, join(SKILLS, name));
    if (existsSync(link) || isLink(link)) {
      if (!lstatSync(link).isSymbolicLink()) {
        console.warn(`! ${target}/${name} is a real folder, left as is`);
        continue;
      }
      if (readlinkSync(link) === to) continue;
      unlinkSync(link);
    }
    symlinkSync(to, link, 'dir');
    console.log(`+ ${target}/${name} → ${to}`);
  }
}
console.log(`skills: ${names.join(', ')}`);

function isLink(path) {
  try {
    return lstatSync(path).isSymbolicLink();
  } catch {
    return false;
  }
}
