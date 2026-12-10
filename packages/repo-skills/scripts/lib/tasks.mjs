/**
 * The task model: plans and phases as markdown files in the folder `tasks.config.json` names.
 * Plain Node ESM, no dependencies; a board UI can read the same frontmatter with any YAML parser.
 *
 *   <tasksDir>/rb-012-261027-1430-csv-export/plan.md                RB-12    (the plan)
 *   <tasksDir>/rb-012-261027-1430-csv-export/phase-01-api-schema.md  RB-12.1  (a phase = one worker ticket)
 *
 * `HF` is the configured prefix. State lives only in each file's own frontmatter; nothing aggregates
 * it into a committed file, so two workers updating two phases never touch the same file.
 */
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const PACKAGE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
export const REPO_ROOT = resolve(PACKAGE_DIR, '../..');
export const TEMPLATES_DIR = join(PACKAGE_DIR, 'templates');
export const CONFIG = JSON.parse(readFileSync(join(PACKAGE_DIR, 'tasks.config.json'), 'utf8'));
export const TASKS_DIR = join(REPO_ROOT, CONFIG.tasksDir);
/** `HF` → ids `RB-12`, folders `rb-012-…`. */
export const PREFIX = CONFIG.prefix.toUpperCase();
const prefix = PREFIX.toLowerCase();

export const STATUSES = ['todo', 'in-progress', 'review', 'blocked', 'done', 'cancelled'];
export const PRIORITIES = ['P0', 'P1', 'P2', 'P3'];
export const AREAS = CONFIG.areas;
/** The model a worker runs on (task-plan skill, *Model per phase*). */
export const MODELS = CONFIG.models;
export const DEFAULT_MODEL = CONFIG.defaultModel;
/** Whether the worker brainstorms options before coding (task-plan skill, *Brainstorm or skip*). */
export const BRAINSTORM = ['yes', 'no'];
/** Statuses that close a phase; a plan is closed when every phase is. */
export const CLOSED = new Set(['done', 'cancelled']);

/** `rb-012-261027-1430-csv-export` → number 12, stamp `261027-1430`, slug `csv-export`. */
const PLAN_DIR = new RegExp(`^${prefix}-(\\d{3,})-(\\d{6}-\\d{4})-([a-z0-9]+(?:-[a-z0-9]+)*)$`);
/** Documents a plan folder may hold besides `plan.md` and its phases; they are not tickets. */
const PLAN_DOCS = ['review.md'];
const PHASE_FILE = /^phase-(\d{2,})-([a-z0-9]+(?:-[a-z0-9]+)*)\.md$/;
const FENCE = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/;

export class TaskError extends Error {}

// ── Frontmatter ─────────────────────────────────────────────────────────────

/** `[a, "b, c", 'd']` items, commas inside quotes kept. */
const LIST_ITEM = /"(?:[^"\\]|\\.)*"|'(?:[^']|'')*'|[^,]+/g;

function parseValue(raw) {
  const v = raw.trim();
  if (v === '' || v === '~' || v === 'null') return '';
  if (v.startsWith('[') && v.endsWith(']')) {
    return (v.slice(1, -1).match(LIST_ITEM) ?? []).map((s) => parseValue(s)).filter((s) => s !== '');
  }
  if (/^-?\d+(\.\d+)?$/.test(v)) return Number(v);
  if (v.startsWith('"') && v.endsWith('"')) {
    try {
      return JSON.parse(v);
    } catch {
      return v.slice(1, -1);
    }
  }
  if (v.startsWith("'") && v.endsWith("'")) return v.slice(1, -1).replace(/''/g, "'");
  return v;
}

/** The flat `key: value` subset the task templates use (strings, numbers, `[a, b]` lists). */
export function parseFrontmatter(raw) {
  raw = raw.replace(/^\uFEFF/, '');
  const match = raw.match(FENCE);
  if (!match) return { data: {}, body: raw };
  const data = {};
  for (const line of match[1].split(/\r?\n/)) {
    const m = line.match(/^([A-Za-z_][\w-]*):(.*)$/);
    if (m) data[m[1]] = parseValue(m[2]);
  }
  return { data, body: raw.slice(match[0].length) };
}

/** Plain scalars YAML would read as something other than a string. */
const YAML_TYPED =
  /^(?:true|false|null|~|[-+]?(?:\d[\d_]*)?\.?\d+(?:e[-+]?\d+)?|0x[\da-f]+|0o[0-7]+|\.inf|\.nan|\d{4}-\d\d-\d\d(?:[Tt ].*)?)$/i;

/**
 * A frontmatter value as the templates and setField write it: valid YAML that js-yaml (the spec
 * hub) and parseValue both read back as the same string. Anything not plainly safe is written as
 * a JSON string, which is also a valid YAML double-quoted scalar (`\\`, `"`, newlines escaped).
 */
export function formatValue(value) {
  if (Array.isArray(value)) return `[${value.map((v) => formatValue(v)).join(', ')}]`;
  if (typeof value === 'number') return String(value);
  const s = String(value ?? '');
  if (s === '') return '';
  const plain = /^[\p{L}\p{N}_./@][\p{L}\p{N}_ ./@()-]*$/u.test(s) && !/\s$/.test(s) && !YAML_TYPED.test(s);
  return plain ? s : JSON.stringify(s);
}

/** Titles are one line: newlines and runs of spaces collapse. */
export const cleanTitle = (text) => String(text).replace(/\s+/g, ' ').trim();

/**
 * Set one key in place (`undefined` removes it), keeping every other line and the body byte for
 * byte. The frontmatter keeps the file's line ending.
 */
export function setField(raw, key, value) {
  const match = raw.match(FENCE);
  if (!match) throw new TaskError('file has no frontmatter');
  const eol = match[0].includes('\r\n') ? '\r\n' : '\n';
  const lines = match[1].split(/\r?\n/);
  const at = lines.findIndex((l) => l.startsWith(`${key}:`));
  if (value === undefined) {
    if (at !== -1) lines.splice(at, 1);
  } else {
    const line = `${key}: ${formatValue(value)}`.trimEnd();
    if (at === -1) lines.push(line);
    else lines[at] = line;
  }
  return `---${eol}${lines.join(eol)}${eol}---${eol}${raw.slice(match[0].length)}`;
}

// ── Names ───────────────────────────────────────────────────────────────────

export function slugify(text) {
  const slug = text
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/đ/gi, 'd')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .split('-')
    .slice(0, 6)
    .join('-')
    .slice(0, 60)
    .replace(/-+$/, '');
  if (!slug) throw new TaskError(`cannot make a slug from "${text}"; pass --slug`);
  return slug;
}

/** `261027-1430` in local time. */
export function stamp(date = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${p(date.getFullYear() % 100)}${p(date.getMonth() + 1)}${p(date.getDate())}-${p(date.getHours())}${p(date.getMinutes())}`;
}

export function today(date = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${p(date.getMonth() + 1)}-${p(date.getDate())}`;
}

export function planDirName(number, when, slug) {
  return `${prefix}-${String(number).padStart(3, '0')}-${when}-${slug}`;
}

export function phaseFileName(index, slug) {
  return `phase-${String(index).padStart(2, '0')}-${slug}.md`;
}

/** `RB-12`, `rb-12`, `12` → { plan: 12 }; `RB-12.1` → { plan: 12, phase: 1 }. */
export function parseId(text) {
  const m = String(text)
    .trim()
    .match(new RegExp(`^(?:${prefix}-?)?(\\d+)(?:\\.(\\d+))?$`, 'i'));
  if (!m || Number(m[1]) === 0 || m[2] === '0' || /^0\d/.test(m[2] ?? '')) {
    throw new TaskError(`"${text}" is not a task id (${PREFIX}-12 or ${PREFIX}-12.1)`);
  }
  return { plan: Number(m[1]), phase: m[2] ? Number(m[2]) : undefined };
}

export const formatId = (plan, phase) => (phase ? `${PREFIX}-${plan}.${phase}` : `${PREFIX}-${plan}`);

/** A title without its leading id: `RB-12.1 API schema` → `API schema`. */
export const withoutId = (title) =>
  String(title ?? '').replace(new RegExp(`^${PREFIX}-\\d+(\\.\\d+)?\\s+`), '');

// ── Loading ─────────────────────────────────────────────────────────────────

function readTask(path, kind, extra) {
  const raw = readFileSync(path, 'utf8');
  const { data, body } = parseFrontmatter(raw);
  return { kind, path, rel: relative(REPO_ROOT, path), raw, data, body, ...extra };
}

/** Phases in one plan sharing an index (two workers adding a phase at once). */
export function duplicatePhases(plan) {
  const byIndex = new Map();
  for (const ph of plan.phases) byIndex.set(ph.index, [...(byIndex.get(ph.index) ?? []), ph]);
  return [...byIndex.values()].filter((group) => group.length > 1);
}

/**
 * Every plan with its phases, sorted by number. Folders that do not match the naming are reported
 * by `check`, not thrown here, so one bad folder does not hide the board.
 */
export function loadPlans() {
  if (!existsSync(TASKS_DIR)) return { plans: [], stray: [] };
  const plans = [];
  const stray = [];
  for (const entry of readdirSync(TASKS_DIR, { withFileTypes: true })) {
    if (entry.name.startsWith('.')) continue; // .DS_Store and friends
    if (!entry.isDirectory()) {
      if (entry.name !== '_index.md') stray.push(relative(REPO_ROOT, join(TASKS_DIR, entry.name)));
      continue;
    }
    const m = entry.name.match(PLAN_DIR);
    const dir = join(TASKS_DIR, entry.name);
    if (!m || !existsSync(join(dir, 'plan.md'))) {
      stray.push(relative(REPO_ROOT, dir));
      continue;
    }
    const number = Number(m[1]);
    const plan = readTask(join(dir, 'plan.md'), 'plan', {
      dir,
      dirName: entry.name,
      number,
      stamp: m[2],
      slug: m[3],
      id: formatId(number),
      phases: [],
    });
    for (const file of readdirSync(dir).sort()) {
      if (file === 'plan.md' || PLAN_DOCS.includes(file)) continue;
      if (file.startsWith('.') || !file.endsWith('.md')) continue;
      const pm = file.match(PHASE_FILE);
      if (!pm) {
        stray.push(relative(REPO_ROOT, join(dir, file)));
        continue;
      }
      const index = Number(pm[1]);
      plan.phases.push(
        readTask(join(dir, file), 'phase', { plan, index, slug: pm[2], id: formatId(number, index) }),
      );
    }
    plan.phases.sort((a, b) => a.index - b.index);
    plans.push(plan);
  }
  plans.sort((a, b) => a.number - b.number || a.stamp.localeCompare(b.stamp));
  return { plans, stray };
}

/** Find a plan or phase by id. Two plans sharing a number (a sync race) is an error until renumbered. */
export function findTask(plans, text) {
  const { plan: number, phase } = parseId(text);
  const matches = plans.filter((p) => p.number === number);
  if (matches.length === 0) throw new TaskError(`no plan ${formatId(number)}`);
  if (matches.length > 1) {
    throw new TaskError(
      `${formatId(number)} is used by ${matches.length} plans; run \`pnpm task check\` and renumber one`,
    );
  }
  const plan = matches[0];
  if (phase === undefined) return plan;
  const found = plan.phases.filter((p) => p.index === phase);
  if (found.length === 0) throw new TaskError(`no phase ${formatId(number, phase)}`);
  if (found.length > 1) {
    throw new TaskError(
      `${formatId(number, phase)} is used by ${found.length} phase files; run \`pnpm task check\` and renumber one`,
    );
  }
  return found[0];
}

/**
 * A plan's status is derived from its phases; a plan without phases uses its own field.
 * Any phase moving → in-progress; all closed → done (cancelled if none done).
 */
export function planStatus(plan) {
  if (plan.phases.length === 0) return STATUSES.includes(plan.data.status) ? plan.data.status : 'todo';
  const s = plan.phases.map((p) => p.data.status || 'todo');
  if (s.every((x) => CLOSED.has(x))) return s.includes('done') ? 'done' : 'cancelled';
  if (s.some((x) => x === 'in-progress' || x === 'review')) return 'in-progress';
  if (s.some((x) => x === 'done')) return s.includes('blocked') ? 'blocked' : 'in-progress';
  if (s.includes('blocked')) return 'blocked';
  return 'todo';
}

export function nextPlanNumber(plans) {
  return plans.reduce((max, p) => Math.max(max, p.number), 0) + 1;
}

// ── Writing ─────────────────────────────────────────────────────────────────

export function renderTemplate(name, values) {
  const text = readFileSync(join(TEMPLATES_DIR, name), 'utf8');
  return text
    .replace(/\{\{(\w+)\}\}/g, (_, key) => {
      if (!(key in values)) throw new TaskError(`template ${name} uses unknown {{${key}}}`);
      return String(values[key]);
    })
    .replace(/[ \t]+$/gm, '');
}

export function updateFields(task, fields) {
  let raw = task.raw;
  for (const [key, value] of Object.entries(fields)) raw = setField(raw, key, value);
  writeFileSync(task.path, raw);
  task.raw = raw;
  for (const [key, value] of Object.entries(fields)) {
    if (value === undefined) delete task.data[key];
    else task.data[key] = value;
  }
}
