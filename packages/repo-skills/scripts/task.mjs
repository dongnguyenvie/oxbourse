#!/usr/bin/env node
/**
 * Tasks in the repo instead of an issue tracker (packages/repo-skills/README.md).
 *
 *   pnpm task <command> [args…] [flags]     pnpm task --help
 *
 * Plans and phases are markdown files in `tasksDir` (tasks.config.json). This script never pushes;
 * it commits only for `worktree --start` (one task file). Everything else the caller commits.
 */
import { execFileSync, execSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import {
  AREAS,
  BRAINSTORM,
  CLOSED,
  CONFIG,
  DEFAULT_MODEL,
  MODELS,
  PREFIX,
  PRIORITIES,
  REPO_ROOT,
  STATUSES,
  TASKS_DIR,
  TaskError,
  cleanTitle,
  duplicatePhases,
  findTask,
  formatId,
  formatValue,
  loadPlans,
  nextPlanNumber,
  parseId,
  phaseFileName,
  planDirName,
  planStatus,
  renderTemplate,
  setField,
  slugify,
  stamp,
  today,
  updateFields,
  withoutId,
} from './lib/tasks.mjs';

const BOOLEAN = new Set(['help', 'all', 'json', 'ids', 'dry', 'force', 'setup', 'start', 'remove']);
const VALUED = new Set([
  'slug',
  'priority',
  'specs',
  'owner',
  'number',
  'area',
  'model',
  'brainstorm',
  'blocked-by',
  'note',
  'status',
  'plan',
  'to',
  'test',
  'expected',
  'actual',
  'ref',
  'sync',
  'dir',
  'base',
  'title',
  'append',
  'tokens',
  'from',
]);

/** `--flag value`, `--flag=value`, boolean flags; `--` ends the flags (a title may start with `-`). */
function parseArgs(argv) {
  const positional = [];
  const flags = {};
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--') {
      positional.push(...argv.slice(i + 1));
      break;
    }
    if (!arg.startsWith('--')) {
      positional.push(arg);
      continue;
    }
    const [key, inline] = arg.slice(2).split(/=(.*)/s, 2);
    if (BOOLEAN.has(key)) flags[key] = true;
    else if (!VALUED.has(key)) throw new TaskError(`unknown flag --${key} (pnpm task <command> --help)`);
    else if (inline !== undefined) flags[key] = inline;
    else if (i + 1 < argv.length && !argv[i + 1].startsWith('--')) flags[key] = argv[++i];
    else throw new TaskError(`--${key} needs a value`);
  }
  return { positional, flags };
}

const list = (value) =>
  value === undefined || value === ''
    ? []
    : String(value)
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean);

function oneOf(value, allowed, name) {
  if (!allowed.includes(value))
    throw new TaskError(`${name} must be one of ${allowed.join(', ')} (got "${value}")`);
  return value;
}

function git(cmd) {
  try {
    return execSync(`git ${cmd}`, { cwd: REPO_ROOT, stdio: ['ignore', 'pipe', 'ignore'] })
      .toString()
      .trim();
  } catch {
    return '';
  }
}

const rel = (path) => relative(REPO_ROOT, path);

/** What a worker brief names; neutral defaults, the project's values in tasks.config.json. */
const AGENT_GUIDE = CONFIG.agentGuide ?? 'CLAUDE.md or AGENTS.md';
const COMMIT_FORMAT = CONFIG.commitFormat ?? '';
const FAST_CHECKS = CONFIG.fastChecks ?? 'format, lint, typecheck';
/** One gate command per area (`gates.api`, `gates['*']`), so a worker cannot run a subset of them. */
const GATES = CONFIG.gates ?? {};
const gatesFor = (area) => GATES[area] ?? GATES['*'] ?? null;
const checksFor = (area) => (gatesFor(area) ? `\`${gatesFor(area)}\`` : FAST_CHECKS);
/** Lines every brief carries (toolchain PATH, versions), so the coordinator does not hand-write them. */
const TOOLCHAIN = CONFIG.toolchain ?? [];
/** Fix phases are small and exact: the cheapest model unless the bug needs design (`--model`). */
const FIX_MODEL = CONFIG.fixModel ?? (MODELS.includes('haiku') ? 'haiku' : DEFAULT_MODEL);
/** A plan's integration branch: `planBranch` in its frontmatter (plans may share one), else plan/<id>. */
const planBranchOf = (plan) => plan.data.planBranch || `plan/${plan.id.toLowerCase()}`;
const MODES = ['coordinated', 'solo'];

/** git with an argument list (paths may contain spaces); throws with git's message on failure. */
function gitRun(args, cwd = REPO_ROOT) {
  try {
    return execFileSync('git', args, { cwd, stdio: ['ignore', 'pipe', 'pipe'] })
      .toString()
      .trim();
  } catch (error) {
    throw new TaskError(`git ${args.join(' ')}: ${String(error.stderr || error.message).trim()}`);
  }
}

/**
 * Add a line at the end of the `## <heading>` section. A missing section is created before
 * `## <before>` when that exists, else last.
 */
function appendToSection(task, heading, line, before) {
  let raw = task.raw.replace(/\s*$/, '\n');
  const at = new RegExp(`^## ${heading}[ \\t]*$`, 'm');
  if (!at.test(raw)) {
    const anchor = before ? raw.search(new RegExp(`^## ${before}[ \\t]*$`, 'm')) : -1;
    raw =
      anchor === -1
        ? `${raw}\n## ${heading}\n`
        : `${raw.slice(0, anchor)}## ${heading}\n\n${raw.slice(anchor)}`;
  }
  const head = raw.search(at);
  const next = raw.slice(head + 1).search(/^## /m);
  const end = next === -1 ? raw.length : head + 1 + next;
  let section = raw.slice(head, end).replace(/\s*$/, '\n');
  if (section.endsWith(`## ${heading}\n`)) section += '\n';
  section += `${line}\n`;
  raw = raw.slice(0, head) + section + (next === -1 ? '' : `\n${raw.slice(end)}`);
  writeFileSync(task.path, raw);
  task.raw = raw;
}

/** Add a dated line at the end of the `## Log` section (created last if missing). */
function appendLog(task, line) {
  appendToSection(task, 'Log', `- ${today()} ${line}`);
}

const PHASES_END = '<!-- phases:end -->';

function phaseRow(ph) {
  const blockedBy = (ph.data.blocked_by ?? []).join(', ') || '—';
  return `| [${ph.id}](./${basename(ph.path, '.md')}) | ${withoutId(ph.data.title)} | ${ph.data.area} | ${ph.data.model} | ${ph.data.brainstorm} | ${blockedBy} |`;
}

/** Rewrite the plan's phase table from the phases' frontmatter (titles, models, blockers change). */
function syncTable(plan) {
  if (!plan.raw.includes(PHASES_END)) {
    console.warn(`warn: ${plan.rel} has no ${PHASES_END}; the phase table is not updated`);
    return;
  }
  const cut = plan.raw.indexOf(PHASES_END);
  // Only the rows right above the marker: a phase link in another table (Sizing, Design) stays.
  const rows = new RegExp(`(?:(?<=^|\\n)\\| \\[${PREFIX}-\\d+\\.\\d+\\]\\(.*\\r?\\n)+$`);
  const head = plan.raw.slice(0, cut).replace(rows, '');
  const body = plan.phases.map((ph) => `${phaseRow(ph)}\n`).join('');
  plan.raw = head + body + plan.raw.slice(cut);
  writeFileSync(plan.path, plan.raw);
}

/** Canonical ids for a `--blocked-by` / `blocked_by=` list; every one must exist. */
function taskIds(plans, value) {
  return list(value).map((b) => findTask(plans, b).id);
}

// ── Commands ────────────────────────────────────────────────────────────────

function cmdNew({ positional, flags }) {
  const title = cleanTitle(positional.join(' '));
  if (!title)
    throw new TaskError('usage: pnpm task new "<title>" [--slug s] [--priority P2] [--specs RULE-1,RULE-2]');
  const { plans } = loadPlans();
  const number = flags.number ? parseId(flags.number).plan : nextPlanNumber(plans);
  if (plans.some((p) => p.number === number)) throw new TaskError(`${formatId(number)} is taken`);
  const slug = flags.slug ? slugify(flags.slug) : slugify(title);
  const dirName = planDirName(number, stamp(), slug);
  const dir = join(TASKS_DIR, dirName);
  if (existsSync(dir)) throw new TaskError(`${rel(dir)} already exists`);

  const id = formatId(number);
  const content = renderTemplate('plan.md', {
    id,
    title,
    fullTitle: formatValue(`${id} ${title}`),
    priority: oneOf(flags.priority ?? 'P2', PRIORITIES, '--priority'),
    owner: formatValue(flags.owner ?? ''),
    specs: formatValue(list(flags.specs)),
    created: today(),
    order: number,
  });
  if (flags.dry) return console.log(`would create ${rel(dir)}/plan.md\n\n${content}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'plan.md'), content);
  console.log(`${id}  ${rel(dir)}/plan.md`);
  console.log(`\nnext:
  fill plan.md, then add phases:  pnpm task phase ${id} "<title>" --area ${AREAS[0]}
  claim the number:               git add ${rel(dir)} && git commit -m "tasks: plan ${title}" -m "${id}", then sync`);
}

/** Write a phase file from `template` and list it in plan.md; shared by `phase` and `fix`. */
function createPhase(plans, plan, title, flags, template = 'phase.md', extra = {}) {
  title = cleanTitle(title);
  const index = plan.phases.reduce((max, p) => Math.max(max, p.index), 0) + 1;
  const file = phaseFileName(index, flags.slug ? slugify(flags.slug) : slugify(title));
  const id = formatId(plan.number, index);
  const blockedBy = taskIds(plans, flags['blocked-by']);
  const model = oneOf(flags.model ?? DEFAULT_MODEL, MODELS, '--model');
  const brainstorm = oneOf(flags.brainstorm ?? 'no', BRAINSTORM, '--brainstorm');
  const content = renderTemplate(template, {
    id,
    title,
    fullTitle: formatValue(`${id} ${title}`),
    plan: plan.id,
    area: oneOf(flags.area, AREAS, '--area'),
    model,
    brainstorm,
    priority: oneOf(flags.priority ?? plan.data.priority ?? 'P2', PRIORITIES, '--priority'),
    owner: formatValue(flags.owner ?? ''),
    blockedBy: formatValue(blockedBy),
    specs: formatValue(flags.specs ? list(flags.specs) : (plan.data.specs ?? [])),
    created: today(),
    order: index,
    fastChecks: checksFor(flags.area),
    ...extra,
  });
  const path = join(plan.dir, file);
  if (flags.dry) {
    console.log(`would create ${rel(path)}\n\n${content}`);
    return null;
  }
  writeFileSync(path, content);

  // The plan's phase list is written once per phase, by whoever plans; statuses stay in the phases.
  const row = `| [${id}](./${file.replace(/\.md$/, '')}) | ${title} | ${flags.area} | ${model} | ${brainstorm} | ${blockedBy.join(', ') || '—'} |`;
  if (plan.raw.includes(PHASES_END)) {
    plan.raw = plan.raw.replace(PHASES_END, () => `${row}\n${PHASES_END}`);
    writeFileSync(plan.path, plan.raw);
  } else {
    console.warn(`warn: ${plan.rel} has no ${PHASES_END}; add the row by hand:\n  ${row}`);
  }
  console.log(`${id}  ${rel(path)}`);
  return { id, path };
}

function cmdPhase({ positional, flags }) {
  const [planIdText, ...words] = positional;
  const title = words.join(' ').trim();
  if (!planIdText || !title || !flags.area) {
    throw new TaskError(
      `usage: pnpm task phase ${PREFIX}-12 "<title>" --area ${AREAS.join('|')} [--model ${DEFAULT_MODEL}] [--brainstorm no] [--slug s] [--priority P1] [--blocked-by ${PREFIX}-12.1] [--owner name]`,
    );
  }
  const { plans } = loadPlans();
  const plan = findTask(plans, planIdText);
  if (plan.kind !== 'plan') throw new TaskError(`${planIdText} is a phase; pass the plan id`);
  createPhase(plans, plan, title, flags);
}

/**
 * A bug the test phase found in implementation code becomes its own fix phase: the test worker
 * does not fix it. The fix phase runs fast checks only and is added to the test phase's
 * `blocked_by`. A test phase that has run (in progress, review, closed) moves to `blocked`, gets
 * `rerun: yes`, and `next` hands it out again once every fix is closed, to rerun what failed; a
 * `todo` test phase (a gate failure the coordinator found before the tests ran) stays `todo`.
 * The model defaults to `fixModel` (the cheapest): a fix with an exact file and test needs no more.
 * `--title` keeps the title short; the long text then goes to *Actual*.
 */
function cmdFix({ positional, flags }) {
  const [testIdText, ...words] = positional;
  const what = words.join(' ').trim();
  if (!testIdText || !what || !flags.area) {
    throw new TaskError(
      `usage: pnpm task fix ${PREFIX}-12.5 "<wrong behaviour>" --area <area> [--title "<short>"] [--model ${MODELS.join('|')}] [--test "<failing test>"] [--expected "…"] [--actual "…"]`,
    );
  }
  const { plans } = loadPlans();
  const testPhase = findTask(plans, testIdText);
  if (testPhase.kind !== 'phase')
    throw new TaskError(`${testIdText} is a plan; pass the test phase that found the bug`);
  if (testPhase.data.area !== 'test') console.warn(`warn: ${testPhase.id} is not an area: test phase`);
  const short = flags.title ? cleanTitle(flags.title) : what;
  const title = /^fix\b/i.test(short) ? short : `Fix: ${short}`;
  // With --title the bug text is not in the title, so it leads *Actual* (before --actual).
  const actual = flags.title ? [what, flags.actual].filter(Boolean).join(': ') : flags.actual;
  const fixFlags = { ...flags, model: flags.model ?? FIX_MODEL, 'blocked-by': undefined };
  const created = createPhase(plans, testPhase.plan, title, fixFlags, 'fix.md', {
    fixes: testPhase.id,
    fixesLink: `./${basename(testPhase.path, '.md')}`,
    test: flags.test ? cleanTitle(flags.test) : '<!-- the failing test: file and name, or the command -->',
    expected: flags.expected ? cleanTitle(flags.expected) : '<!-- what the spec / test expects -->',
    actual: actual ? cleanTitle(actual) : '<!-- what happens instead (error, wrong value) -->',
  });
  if (!created) return;

  const blockedBy = [...new Set([...(testPhase.data.blocked_by ?? []), created.id])];
  updateFields(testPhase, { blocked_by: blockedBy });
  // The test phase's row lists its blockers: rewrite the table with the new fix phase loaded.
  if (testPhase.plan.raw.includes(PHASES_END)) syncTable(findTask(loadPlans().plans, testPhase.plan.id));
  const status = testPhase.data.status || 'todo';
  if (status === 'todo' || status === 'blocked') {
    updateFields(testPhase, { updated: today() });
    appendLog(testPhase, `waiting for ${created.id} too`);
    console.log(`${testPhase.id}  ${status}, blocked by ${blockedBy.join(', ')}`);
  } else {
    updateFields(testPhase, { rerun: 'yes' });
    setStatus(testPhase, 'blocked', `waiting for ${created.id}`);
  }
}

function statusOf(task) {
  return task.kind === 'plan' ? planStatus(task) : task.data.status || 'todo';
}

function cmdList({ flags }) {
  const { plans } = loadPlans();
  const wantStatus = flags.status ? list(flags.status).map((s) => oneOf(s, STATUSES, '--status')) : null;
  if (flags.plan) findTask(plans, flags.plan);
  if (flags.area) oneOf(flags.area, AREAS, '--area');
  // Asking for a closed status means wanting closed plans too.
  const showClosed = flags.all || flags.plan || wantStatus?.some((s) => CLOSED.has(s));
  const rows = [];
  for (const plan of plans) {
    if (flags.plan && plan.number !== parseId(flags.plan).plan) continue;
    const pStatus = planStatus(plan);
    if (!showClosed && CLOSED.has(pStatus)) continue;
    const phases = plan.phases.filter((ph) => {
      const s = ph.data.status || 'todo';
      if (wantStatus && !wantStatus.includes(s)) return false;
      if (!wantStatus && !flags.all && CLOSED.has(s)) return false;
      if (flags.owner && ph.data.owner !== flags.owner) return false;
      if (flags.area && ph.data.area !== flags.area) return false;
      return true;
    });
    const filtering = wantStatus || flags.owner || flags.area;
    if (filtering && phases.length === 0 && plan.phases.length > 0) continue;
    if (filtering && plan.phases.length === 0) {
      if (wantStatus && !wantStatus.includes(pStatus)) continue;
      if (flags.owner && plan.data.owner !== flags.owner) continue;
      if (flags.area) continue;
    }
    rows.push({ plan, pStatus, phases });
  }

  if (flags.json) {
    const json = rows.map(({ plan, pStatus, phases }) => ({
      id: plan.id,
      title: withoutId(plan.data.title),
      status: pStatus,
      priority: plan.data.priority,
      path: plan.rel,
      phases: phases.map((ph) => ({
        id: ph.id,
        title: withoutId(ph.data.title),
        status: ph.data.status || 'todo',
        area: ph.data.area,
        model: ph.data.model,
        brainstorm: ph.data.brainstorm,
        priority: ph.data.priority,
        owner: ph.data.owner || '',
        blockedBy: ph.data.blocked_by ?? [],
        path: ph.rel,
      })),
    }));
    return console.log(JSON.stringify(json, null, 2));
  }

  if (rows.length === 0)
    return console.log(
      flags.all ? 'no tasks yet: pnpm task new "<title>"' : 'nothing open (--all shows closed tasks)',
    );
  for (const { plan, pStatus, phases } of rows) {
    const done = plan.phases.filter((p) => CLOSED.has(p.data.status)).length;
    const progress = plan.phases.length ? ` ${done}/${plan.phases.length}` : '';
    console.log(
      `\n${plan.id.padEnd(8)} ${pStatus.padEnd(11)} ${plan.data.priority ?? ''}  ${withoutId(plan.data.title)}${progress}`,
    );
    for (const ph of phases) {
      const blocked = (ph.data.blocked_by ?? []).length ? `  ⟵ ${ph.data.blocked_by.join(', ')}` : '';
      const owner = ph.data.owner ? `  @${ph.data.owner}` : '';
      console.log(
        `  ${ph.id.padEnd(8)} ${(ph.data.status || 'todo').padEnd(11)} ${String(ph.data.area ?? '').padEnd(6)} ${String(ph.data.model ?? '').padEnd(6)} ${withoutId(ph.data.title)}${ph.data.brainstorm === 'yes' ? '  [brainstorm]' : ''}${owner}${blocked}`,
      );
    }
  }
}

function cmdShow({ positional }) {
  const task = findTask(loadPlans().plans, positional[0] ?? '');
  console.log(`${task.rel}  (${statusOf(task)})\n`);
  console.log(task.raw);
}

function cmdPath({ positional }) {
  console.log(findTask(loadPlans().plans, positional[0] ?? '').rel);
}

const PRIORITY_RANK = Object.fromEntries(PRIORITIES.map((p, i) => [p, i]));

/** A test phase that ran its tests and created fix phases (`pnpm task fix` set `rerun: yes`). */
const reopenedTest = (ph) => ph.data.area === 'test' && ph.data.rerun === 'yes';

/**
 * Phases ready to take, by priority then plan and phase: `todo` with every blocker closed, and a
 * `blocked` test phase whose fix phases are all closed (it reruns what failed).
 */
function cmdNext({ flags }) {
  const { plans } = loadPlans();
  if (flags.area) oneOf(flags.area, AREAS, '--area');
  if (flags.model) oneOf(flags.model, MODELS, '--model');
  // `--plan A,B`: the plans of one run (they may share a plan branch); without it, every plan.
  const planNumbers = list(flags.plan).map((p) => (findTask(plans, p), parseId(p).plan));
  const closed = (id) => {
    try {
      return CLOSED.has(statusOf(findTask(plans, id)));
    } catch {
      return false;
    }
  };
  const ready = plans
    .filter((plan) => planNumbers.length === 0 || planNumbers.includes(plan.number))
    .flatMap((plan) => plan.phases)
    .filter((ph) => {
      const status = ph.data.status || 'todo';
      return status === 'todo' || (status === 'blocked' && reopenedTest(ph));
    })
    .filter((ph) => (ph.data.blocked_by ?? []).every(closed))
    .filter((ph) => !flags.area || ph.data.area === flags.area)
    .filter((ph) => !flags.model || ph.data.model === flags.model)
    .sort(
      (a, b) =>
        (PRIORITY_RANK[a.data.priority] ?? 9) - (PRIORITY_RANK[b.data.priority] ?? 9) ||
        a.plan.number - b.plan.number ||
        a.index - b.index,
    );
  if (flags.json) {
    return console.log(
      JSON.stringify(
        ready.map((ph) => ({
          id: ph.id,
          title: withoutId(ph.data.title),
          area: ph.data.area,
          model: ph.data.model,
          brainstorm: ph.data.brainstorm,
          priority: ph.data.priority,
          status: ph.data.status || 'todo',
          path: ph.rel,
        })),
        null,
        2,
      ),
    );
  }
  if (ready.length === 0) return console.log('no phase is ready (pnpm task list shows what is blocked)');
  for (const ph of ready) {
    console.log(
      `${ph.id.padEnd(8)} ${String(ph.data.priority ?? '').padEnd(3)} ${String(ph.data.area ?? '').padEnd(6)} ${String(ph.data.model ?? '').padEnd(6)} ${withoutId(ph.data.title)}${ph.data.brainstorm === 'yes' ? '  [brainstorm]' : ''}${ph.data.status === 'blocked' ? '  [rerun]' : ''}`,
    );
  }
}

/** A plan with phases has no status of its own; moving it means moving a phase. */
function movable(task) {
  if (task.kind === 'plan' && task.phases.length > 0) {
    throw new TaskError(
      `${task.id} has phases; its status follows them. Move a phase (${task.phases[0].id}, …)`,
    );
  }
  return task;
}

/** `95` → `1h 35m`. */
const duration = (minutes) =>
  minutes >= 60 ? `${Math.floor(minutes / 60)}h ${minutes % 60}m` : `${minutes}m`;

/**
 * `extra.tokens` (from `done --tokens`) is recorded with the minutes from `started_at` to now, so
 * plans can size phases and pick models from data (`pnpm task stats`).
 */
function setStatus(task, status, note, extra = {}) {
  const from = task.data.status || 'todo';
  const fields = { status, updated: today() };
  if (status === 'in-progress' && !task.data.started) fields.started = today();
  if (status === 'in-progress' && !task.data.started_at) fields.started_at = new Date().toISOString();
  // Dates describe the current state: reopening drops `finished`, back to todo drops `started`.
  fields.finished = status === 'done' ? today() : undefined;
  let spent = '';
  if (status === 'done') {
    const since = Date.parse(task.data.started_at ?? '');
    if (!Number.isNaN(since)) {
      // A rerun (test phase after its fixes) adds to the earlier minutes.
      fields.minutes =
        (Number(task.data.minutes) || 0) + Math.max(0, Math.round((Date.now() - since) / 60000));
      fields.started_at = undefined;
      spent = ` in ${duration(fields.minutes)}`;
    }
    if (extra.tokens !== undefined) fields.tokens = (Number(task.data.tokens) || 0) + extra.tokens;
  }
  if (status === 'blocked' && task.data.started_at) {
    const since = Date.parse(task.data.started_at);
    if (!Number.isNaN(since)) {
      fields.minutes =
        (Number(task.data.minutes) || 0) + Math.max(0, Math.round((Date.now() - since) / 60000));
      fields.started_at = undefined;
    }
  }
  if (status === 'todo')
    Object.assign(fields, {
      started: undefined,
      started_at: undefined,
      rerun: undefined,
      minutes: undefined,
      tokens: undefined,
    });
  updateFields(task, fields);
  const who = task.data.owner ? ` (${task.data.owner})` : '';
  appendLog(task, `${from} → ${status}${who}${spent}${note ? `: ${note}` : ''}`);
  console.log(`${task.id}  ${from} → ${status}${spent}  ${task.rel}`);
}

function cmdStart({ positional, flags }) {
  const { plans } = loadPlans();
  const task = movable(findTask(plans, positional[0] ?? ''));
  const open = (task.data.blocked_by ?? []).filter((b) => {
    try {
      return !CLOSED.has(statusOf(findTask(plans, b)));
    } catch {
      return true;
    }
  });
  if (open.length) console.warn(`warn: ${task.id} is blocked by ${open.join(', ')}, not done yet`);
  const status = task.data.status || 'todo';
  if (!flags.force && CLOSED.has(status)) {
    throw new TaskError(
      `${task.id} is ${status}; reopen it with \`pnpm task status ${task.id} todo\` or pass --force`,
    );
  }
  const branch = git('branch --show-current');
  // `worktree --start` records the worktree branch as owner: the worker on that branch is it.
  const recorded = task.data.owner || '';
  const mine =
    recorded !== '' && !flags.owner && (recorded === branch || recorded === git('config user.name'));
  const owner = flags.owner ?? (mine ? recorded : git('config user.name'));
  if (!flags.force && status === 'in-progress' && recorded) {
    if (!mine && recorded !== owner)
      throw new TaskError(`${task.id} is in progress by ${recorded}; pass --force to take it over`);
    if (!flags.note) return console.log(`${task.id}  already in progress (${recorded})  ${task.rel}`);
  }
  updateFields(task, { owner, ...(branch ? { branch } : {}) });
  setStatus(task, 'in-progress', flags.note);
}

function cmdStatus({ positional, flags }) {
  const [idText, status] = positional;
  if (!idText || !status)
    throw new TaskError(`usage: pnpm task status ${PREFIX}-12.1 <${STATUSES.join('|')}> [--note "why"]`);
  const task = movable(findTask(loadPlans().plans, idText));
  setStatus(task, oneOf(status, STATUSES, 'status'), flags.note);
}

function cmdDone({ positional, flags }) {
  const task = movable(findTask(loadPlans().plans, positional[0] ?? ''));
  let tokens;
  if (flags.tokens !== undefined) {
    const digits = String(flags.tokens).replace(/[_,]/g, '');
    tokens = Number(digits);
    if (!/^\d+$/.test(digits)) throw new TaskError(`--tokens must be a whole number (got "${flags.tokens}")`);
  }
  setStatus(task, 'done', flags.note, { tokens });
}

const SETTABLE = {
  title: (v) => cleanTitle(v),
  owner: (v) => v,
  priority: (v) => oneOf(v, PRIORITIES, 'priority'),
  area: (v) => oneOf(v, AREAS, 'area'),
  model: (v) => oneOf(v, MODELS, 'model'),
  brainstorm: (v) => oneOf(v, BRAINSTORM, 'brainstorm'),
  branch: (v) => v,
  blocked_by: (v, plans) => taskIds(plans, v),
  specs: (v) => list(v),
  planBranch: (v) => v,
  mode: (v) => (v === '' ? '' : oneOf(v, MODES, 'mode')),
};
/** Keys that only mean something on a phase, and on a plan. */
const PHASE_ONLY = new Set(['area', 'model', 'brainstorm', 'branch', 'blocked_by']);
const PLAN_ONLY = new Set(['planBranch', 'mode']);
/** Keys the plan's phase table shows. */
const IN_TABLE = new Set(['title', 'area', 'model', 'brainstorm', 'blocked_by']);

function cmdSet({ positional }) {
  const [idText, ...pairs] = positional;
  if (!idText || pairs.length === 0) {
    throw new TaskError(
      `usage: pnpm task set ${PREFIX}-12.1 key=value … (keys: ${Object.keys(SETTABLE).join(', ')})`,
    );
  }
  const { plans } = loadPlans();
  const task = findTask(plans, idText);
  const fields = { updated: today() };
  let retitled = null;
  for (const pair of pairs) {
    if (!pair.includes('=')) throw new TaskError(`"${pair}" is not key=value (use key= to clear a field)`);
    const [key, value] = pair.split(/=(.*)/s, 2);
    if (!SETTABLE[key])
      throw new TaskError(`cannot set "${key}" (keys: ${Object.keys(SETTABLE).join(', ')})`);
    if (task.kind === 'plan' && PHASE_ONLY.has(key))
      throw new TaskError(`${key} is set on phases, not on a plan`);
    if (task.kind === 'phase' && PLAN_ONLY.has(key))
      throw new TaskError(`${key} is set on the plan (${task.plan.id}), not on a phase`);
    if (key === 'title') {
      // `title=OXB-12.1 New` and `title=New` mean the same: the id is added once.
      retitled = SETTABLE.title(value).replace(new RegExp(`^${task.id.replace('.', '\\.')} `), '');
      if (!retitled) throw new TaskError('title cannot be empty');
      fields.title = `${task.id} ${retitled}`;
    } else {
      fields[key] = SETTABLE[key](value, plans);
    }
  }
  updateFields(task, fields);
  if (retitled) {
    // The body heading repeats the title.
    const heading = new RegExp(`^# ${task.id.replace('.', '\\.')} .*$`, 'm');
    if (heading.test(task.raw)) {
      // A function, so a `$&` in the title is not a replacement pattern.
      task.raw = task.raw.replace(heading, () => `# ${task.id} ${retitled}`);
      writeFileSync(task.path, task.raw);
    }
  }
  if (task.kind === 'phase' && pairs.some((p) => IN_TABLE.has(p.split('=')[0]))) syncTable(task.plan);
  console.log(`${task.id}  ${pairs.join(' ')}  ${task.rel}`);
}

function cmdTable({ positional }) {
  const plan = findTask(loadPlans().plans, positional[0] ?? '');
  if (plan.kind !== 'plan') throw new TaskError(`${plan.id} is a phase; pass the plan id`);
  syncTable(plan);
  console.log(`${plan.id}  phase table rewritten from ${plan.phases.length} phase file(s)  ${plan.rel}`);
}

/**
 * A follow-up for a phase that has not run yet (`--from` the phase that found it), so the
 * coordinator does not hand-edit tickets. A note must not grow a queued phase past its title: for
 * new work, add a phase (or `fix`).
 */
function cmdNote({ positional, flags }) {
  const [idText, ...words] = positional;
  const text = cleanTitle(words.join(' '));
  if (!idText || !text)
    throw new TaskError(`usage: pnpm task note ${PREFIX}-12.3 "<follow-up>" [--from ${PREFIX}-12.1]`);
  const { plans } = loadPlans();
  const task = findTask(plans, idText);
  const from = flags.from ? ` (from ${findTask(plans, flags.from).id})` : '';
  appendToSection(task, 'Notes', `- ${text}${from}`, 'Log');
  updateFields(task, { updated: today() });
  if (task.kind === 'phase' && CLOSED.has(task.data.status))
    console.warn(
      `warn: ${task.id} is ${task.data.status}; a follow-up for closed work is a new phase or a fix`,
    );
  console.log(`${task.id}  note added  ${task.rel}`);
}

/**
 * A decision made during a run: written in the plan's *Decisions* (workers re-read it after
 * merging the plan branch) and listed with every open phase, so the coordinator tells all of them.
 */
function cmdDecide({ positional }) {
  const [idText, ...words] = positional;
  const text = cleanTitle(words.join(' '));
  if (!idText || !text) throw new TaskError(`usage: pnpm task decide ${PREFIX}-12 "<decision>"`);
  const { plans } = loadPlans();
  const found = findTask(plans, idText);
  const plan = found.kind === 'plan' ? found : found.plan;
  appendToSection(plan, 'Decisions', `- ${today()} ${text}`, 'Phases');
  const open = plan.phases.filter((ph) => !CLOSED.has(ph.data.status || 'todo'));
  console.log(`${plan.id}  decision added  ${plan.rel}`);
  if (open.length)
    console.log(
      `\ntell the workers of: ${open.map((ph) => `${ph.id} (${ph.data.status || 'todo'})`).join(', ')}\n` +
        (plan.data.mode === 'solo'
          ? 'commit plan.md and sync; running workers: sync and re-read *Decisions*'
          : `commit plan.md on ${planBranchOf(plan)}; running workers: git merge ${planBranchOf(plan)} and re-read *Decisions*`),
    );
}

/**
 * Time and tokens per model, area and plan from the closed phases (`done` records minutes, and
 * tokens when given), plus the fix phases in each group and the test phases that found the most:
 * data for sizing phases.
 */
function cmdStats({ flags }) {
  const { plans } = loadPlans();
  const planNumbers = list(flags.plan).map((p) => (findTask(plans, p), parseId(p).plan));
  const phases = plans
    .filter((p) => planNumbers.length === 0 || planNumbers.includes(p.number))
    .flatMap((p) => p.phases);
  const fixedBy = new Map();
  for (const ph of phases)
    if (ph.data.fixes) fixedBy.set(ph.data.fixes, (fixedBy.get(ph.data.fixes) ?? 0) + 1);
  const group = (key) => {
    const rows = new Map();
    for (const ph of phases) {
      const k = String(key(ph) ?? '—');
      const r = rows.get(k) ?? { phases: 0, done: 0, fixes: 0, minutes: 0, timed: 0, tokens: 0 };
      r.phases += 1;
      if (ph.data.status === 'done') r.done += 1;
      if (ph.data.fixes) r.fixes += 1;
      if (Number(ph.data.minutes) > 0) {
        r.minutes += Number(ph.data.minutes);
        r.timed += 1;
      }
      r.tokens += Number(ph.data.tokens) || 0;
      rows.set(k, r);
    }
    return rows;
  };
  const tables = {
    model: group((ph) => ph.data.model),
    area: group((ph) => ph.data.area),
    plan: group((ph) => ph.plan.id),
  };
  if (flags.json) {
    const json = Object.fromEntries(
      Object.entries(tables).map(([name, rows]) => [name, Object.fromEntries(rows)]),
    );
    return console.log(JSON.stringify(json, null, 2));
  }
  if (phases.length === 0) return console.log('no phases');
  for (const [name, rows] of Object.entries(tables)) {
    console.log(`\nby ${name}`);
    console.log(`  ${''.padEnd(10)} phases  done  fix-phases  time (avg)        tokens`);
    for (const [k, r] of rows) {
      const avg = r.timed ? `${duration(r.minutes)} (${duration(Math.round(r.minutes / r.timed))})` : '—';
      console.log(
        `  ${k.padEnd(10)} ${String(r.phases).padStart(6)}  ${String(r.done).padStart(4)}  ${String(r.fixes).padStart(10)}  ${avg.padEnd(17)} ${r.tokens ? r.tokens.toLocaleString('en') : '—'}`,
      );
    }
  }
  const worst = [...fixedBy].sort((a, b) => b[1] - a[1]).slice(0, 5);
  if (worst.length)
    console.log(
      `\nmost fix phases: ${worst.map(([id, n]) => `${id} ${n}`).join(', ')} (test phases that found them)`,
    );
}

function cmdCheck({ flags }) {
  const { plans, stray } = loadPlans();
  const errors = [];
  const warnings = [];

  // --ids (the sync script) only looks for duplicate numbers; a stray file must not block a sync.
  if (!flags.ids) {
    for (const s of stray) {
      errors.push(
        `${s}: not a plan folder (${PREFIX.toLowerCase()}-NNN-YYMMDD-HHMM-slug/plan.md) or phase file (phase-NN-slug.md)`,
      );
    }
  }

  // What already exists on `--ref` (the integration branch) keeps its number: other commits may
  // cite it. Without a ref, or when both or neither exist there, the earlier timestamp keeps it.
  const onRef = new Set(
    flags.ref
      ? git(`ls-tree -r --name-only ${JSON.stringify(flags.ref)} -- ${JSON.stringify(rel(TASKS_DIR))}`)
          .split('\n')
          .filter(Boolean)
          .map((f) => join(REPO_ROOT, f))
      : [],
  );
  const pushed = (path) => onRef.has(path);
  const byNumber = new Map();
  for (const plan of plans) byNumber.set(plan.number, [...(byNumber.get(plan.number) ?? []), plan]);
  for (const [number, group] of byNumber) {
    if (group.length < 2) continue;
    const [keep, ...move] = [...group].sort(
      (a, b) => Number(pushed(b.path)) - Number(pushed(a.path)) || a.stamp.localeCompare(b.stamp),
    );
    for (const m of move) {
      errors.push(
        `${formatId(number)} is used by ${keep.dirName} and ${m.dirName}; move ${m.dirName}: pnpm task renumber ${m.dirName}`,
      );
    }
  }
  for (const plan of plans) {
    for (const group of duplicatePhases(plan)) {
      // Without a ref: the row listed first in plan.md (after a rebase, upstream's rows come first).
      const row = (ph) => {
        const at = plan.raw.indexOf(`(./${basename(ph.path, '.md')})`);
        return at === -1 ? Infinity : at;
      };
      const [keep, ...move] = [...group].sort(
        (a, b) => Number(pushed(b.path)) - Number(pushed(a.path)) || row(a) - row(b),
      );
      for (const m of move) {
        const file = `${plan.dirName}/${basename(m.path)}`;
        errors.push(
          `${m.id} is used by ${basename(keep.path)} and ${basename(m.path)}; move it: pnpm task renumber ${file}`,
        );
      }
    }
  }

  if (!flags.ids) {
    const ids = new Set(plans.flatMap((p) => [p.id, ...p.phases.map((ph) => ph.id)]));
    for (const plan of plans) {
      const tasks = [plan, ...plan.phases];
      for (const t of tasks) {
        const d = t.data;
        if (d.id !== t.id) errors.push(`${t.rel}: id is "${d.id}", expected ${t.id} (from the path)`);
        if (!String(d.title ?? '').startsWith(`${t.id} `))
          errors.push(`${t.rel}: title must start with "${t.id} "`);
        if (d.priority && !PRIORITIES.includes(d.priority)) errors.push(`${t.rel}: priority "${d.priority}"`);
        if (t.kind === 'phase') {
          if (!STATUSES.includes(d.status))
            errors.push(`${t.rel}: status "${d.status}" (${STATUSES.join(', ')})`);
          if (!AREAS.includes(d.area)) errors.push(`${t.rel}: area "${d.area}" (${AREAS.join(', ')})`);
          if (!MODELS.includes(d.model)) errors.push(`${t.rel}: model "${d.model}" (${MODELS.join(', ')})`);
          if (!BRAINSTORM.includes(d.brainstorm))
            errors.push(`${t.rel}: brainstorm "${d.brainstorm}" (yes, no)`);
          if (d.plan !== plan.id) errors.push(`${t.rel}: plan is "${d.plan}", expected ${plan.id}`);
          for (const b of d.blocked_by ?? [])
            if (!ids.has(b)) errors.push(`${t.rel}: blocked_by ${b} does not exist`);
          if (d.fixes && !ids.has(d.fixes)) errors.push(`${t.rel}: fixes ${d.fixes} does not exist`);
          if (d.status === 'in-progress' && !d.owner) warnings.push(`${t.rel}: in progress with no owner`);
        } else if (plan.phases.length === 0 && d.status && !STATUSES.includes(d.status)) {
          errors.push(`${t.rel}: status "${d.status}"`);
        }
        // An unknown mode would brief workers as coordinated without saying so.
        if (t.kind === 'plan' && d.mode && !MODES.includes(d.mode))
          errors.push(`${t.rel}: mode "${d.mode}" (${MODES.join(', ')})`);
      }
    }
  }

  if (!flags.ids) warnings.push(...ownershipOverlaps(plans));

  for (const w of warnings) console.warn(`warn: ${w}`);
  for (const e of errors) console.error(`error: ${e}`);
  if (errors.length) {
    console.error(`\ntask check: ${errors.length} error(s)`);
    process.exit(1);
  }
  const phases = plans.reduce((n, p) => n + p.phases.length, 0);
  console.log(`task check: ${plans.length} plan(s), ${phases} phase(s), ok`);
}

/** Backticked paths under a phase's `## Files owned` (globs kept as written). */
function ownedFiles(ph) {
  const head = ph.raw.search(/^## Files owned[ \t]*$/m);
  if (head === -1) return [];
  const rest = ph.raw.slice(head + 1);
  const next = rest.search(/^## /m);
  const section = next === -1 ? rest : rest.slice(0, next);
  return [...section.matchAll(/`([^`\s]+)`/g)]
    .map((m) => m[1].replace(/\/\*\*$/, '/'))
    .filter((f) => f.includes('/') || f.includes('.'));
}

/**
 * Two open phases that can run at the same time (neither blocks the other, directly or through
 * a chain) and own the same file: their workers race on it. A warning, not an error: the plan may
 * mean one to append and the other to own it.
 */
function ownershipOverlaps(plans) {
  const all = new Map(plans.flatMap((p) => p.phases.map((ph) => [ph.id, ph])));
  const blockers = (ph, seen = new Set()) => {
    for (const b of ph.data.blocked_by ?? []) {
      if (seen.has(b)) continue;
      seen.add(b);
      const next = all.get(b);
      if (next) blockers(next, seen);
    }
    return seen;
  };
  const open = [...all.values()].filter(
    (ph) => !CLOSED.has(ph.data.status || 'todo') && ph.data.area !== 'test',
  );
  const out = [];
  for (let i = 0; i < open.length; i++) {
    for (let j = i + 1; j < open.length; j++) {
      const [a, b] = [open[i], open[j]];
      if (blockers(a).has(b.id) || blockers(b).has(a.id)) continue;
      const shared = ownedFiles(a).filter((f) => ownedFiles(b).includes(f));
      if (shared.length)
        out.push(
          `${a.id} and ${b.id} can run together and both own ${shared.slice(0, 3).join(', ')}${shared.length > 3 ? ', …' : ''}: give the file to one of them, or make it per-owner files`,
        );
    }
  }
  return out;
}

/** A phase that shares its index with another (two workers adding phases) moves to the next free one. */
function renumberPhase(plans, target) {
  const [dirName, file] = target.split(/[\\/]/).slice(-2);
  const plan = plans.find((p) => p.dirName === dirName);
  const phase = plan?.phases.find((ph) => basename(ph.path) === file);
  if (!phase) throw new TaskError(`no phase file ${target} under ${rel(TASKS_DIR)}`);
  const index = plan.phases.reduce((max, p) => Math.max(max, p.index), 0) + 1;
  const id = formatId(plan.number, index);
  const newFile = phaseFileName(index, phase.slug);
  let raw = phase.raw;
  raw = setField(raw, 'id', id);
  raw = setField(raw, 'title', `${id} ${withoutId(phase.data.title)}`);
  raw = setField(raw, 'order', index);
  const fence = raw.match(/^---\r?\n[\s\S]*?\r?\n---\r?\n?/)[0];
  raw =
    fence +
    raw.slice(fence.length).replace(new RegExp(`^# ${phase.id.replace('.', '\\.')} `, 'm'), `# ${id} `);
  writeFileSync(phase.path, raw);
  renameSync(phase.path, join(plan.dir, newFile));
  const oldLink = `[${phase.id}](./${basename(phase.path, '.md')})`;
  if (plan.raw.includes(oldLink)) {
    writeFileSync(plan.path, plan.raw.replace(oldLink, `[${id}](./${basename(newFile, '.md')})`));
  }
  console.log(`${phase.id} → ${id}  ${rel(join(plan.dir, newFile))}`);
  // A fix phase is named in the blocked_by of the test phase it fixes: that one meant this file.
  const tested = phase.data.fixes && plan.phases.find((ph) => ph.id === phase.data.fixes && ph !== phase);
  if (tested && (tested.data.blocked_by ?? []).includes(phase.id)) {
    updateFields(tested, { blocked_by: tested.data.blocked_by.map((b) => (b === phase.id ? id : b)) });
    console.log(`${tested.id}  blocked_by ${tested.data.blocked_by.join(', ')}`);
  }
  console.log(`\nnext: fix any other blocked_by that meant this phase, commit, sync`);
}

function cmdRenumber({ positional, flags }) {
  const arg = (positional[0] ?? '').replace(/\/+$/, '');
  if (!arg) throw new TaskError('usage: pnpm task renumber <plan folder>[/<phase file>] [--to N]');
  if (arg.endsWith('.md')) return renumberPhase(loadPlans().plans, arg);
  const target = arg.split('/').pop();
  const { plans } = loadPlans();
  const plan = plans.find((p) => p.dirName === target);
  if (!plan) throw new TaskError(`no plan folder ${target} under ${rel(TASKS_DIR)}`);
  const to = flags.to ? parseId(flags.to).plan : nextPlanNumber(plans);
  if (plans.some((p) => p.number === to)) throw new TaskError(`${formatId(to)} is taken`);

  const from = plan.number;
  const swap = (text) =>
    String(text).replace(new RegExp(`\\b${PREFIX}-${from}(?=\\b|\\.)`, 'g'), formatId(to));
  for (const task of [plan, ...plan.phases]) {
    let raw = task.raw;
    raw = setField(raw, 'id', swap(task.data.id));
    raw = setField(raw, 'title', swap(task.data.title));
    if (task.kind === 'plan') raw = setField(raw, 'order', to);
    else raw = setField(raw, 'plan', formatId(to));
    if ((task.data.blocked_by ?? []).length)
      raw = setField(raw, 'blocked_by', task.data.blocked_by.map(swap));
    // Body links and the phase table name the old id too.
    const fence = raw.match(/^---\r?\n[\s\S]*?\r?\n---\r?\n?/)[0];
    raw = fence + swap(raw.slice(fence.length));
    writeFileSync(task.path, raw);
  }
  const newDir = join(TASKS_DIR, planDirName(to, plan.stamp, plan.slug));
  renameSync(plan.dir, newDir);
  console.log(`${formatId(from)} → ${formatId(to)}  ${rel(newDir)}`);
  console.log(
    `\nnext: commit the rename, and update any commit you have not pushed yet that cites ${formatId(from)}`,
  );
}

// ── Workers ─────────────────────────────────────────────────────────────────

/** `OXB-12.1` → branch `task/oxb-12-1`, the same name for its worktree folder. */
const taskBranch = (id) => `task/${id.toLowerCase().replace(/\./g, '-')}`;
/** Inside the repo by default (gitignored), so agents with access to the repo can work there. */
const WORKTREE_ROOT = resolve(REPO_ROOT, CONFIG.worktreeDir ?? '.worktrees');
/** Branches `worktree --start` never commits on: a coordinated plan runs on a plan branch. */
const PROTECTED = new Set([CONFIG.defaultBranch, 'master', 'main'].filter(Boolean));

function gitIgnored(path) {
  try {
    execFileSync('git', ['check-ignore', '-q', path], { cwd: REPO_ROOT, stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

/** The checkout that has `branch` checked out, if any. */
function worktreeOf(branch) {
  const blocks = gitRun(['worktree', 'list', '--porcelain']).split('\n\n');
  const hit = blocks.find((b) => b.split('\n').includes(`branch refs/heads/${branch}`));
  return hit ? hit.split('\n')[0].replace(/^worktree /, '') : '';
}

/**
 * One phase, one git worktree on its own branch, so parallel workers never share a checkout.
 * Plain git: works with or without Orca (an Orca worker can be pointed at the folder). The
 * gitignored skill links are made in the new checkout; --setup runs `worktreeSetup`; --start
 * marks the phase in progress on the current branch (the plan branch, never the default branch)
 * and commits that one file first, so the worktree inherits the state and the next
 * `pnpm task next` does not hand it out again. A worktree or branch left from an earlier run is
 * reused only without --start / --base: a new dispatch starts from the plan branch as it is now.
 */
function cmdWorktree({ positional, flags }) {
  const { plans } = loadPlans();
  const task = findTask(plans, positional[0] ?? '');
  const branch = taskBranch(task.id);
  const dir = flags.dir ? resolve(flags.dir) : join(WORKTREE_ROOT, branch.replace('/', '-'));

  if (flags.remove) {
    const at = worktreeOf(branch) || dir;
    if (existsSync(at)) gitRun(['worktree', 'remove', ...(flags.force ? ['--force'] : []), at]);
    try {
      gitRun(['branch', flags.force ? '-D' : '-d', branch]);
      console.log(`removed ${at} and branch ${branch}`);
    } catch {
      console.log(
        `removed ${at}; kept branch ${branch} (not merged into the current branch; --force deletes it)`,
      );
    }
    return;
  }

  const existing = worktreeOf(branch);
  const hasBranch = gitRun(['branch', '--list', branch]) !== '';
  if ((existing || hasBranch) && (flags.start || flags.base)) {
    throw new TaskError(
      `${existing ? `worktree ${existing}` : `branch ${branch}`} is left from an earlier dispatch: merge ${branch}, run \`pnpm task worktree ${task.id} --remove\`, then this again`,
    );
  }
  if (existing) return console.log(`${task.id}  ${existing}  (branch ${branch}, already there)`);

  const base = flags.base ?? gitRun(['branch', '--show-current']);
  if (!base) throw new TaskError('detached HEAD: pass --base <branch>');
  const inside = !relative(REPO_ROOT, dir).startsWith('..');
  if (inside && !gitIgnored(dir)) {
    throw new TaskError(
      `${rel(dir)} is inside the repo but not gitignored: add ${flags.dir ? rel(dir) : rel(WORKTREE_ROOT)}/ to .gitignore`,
    );
  }
  if (flags.start) {
    if (PROTECTED.has(base) && !flags.force) {
      throw new TaskError(
        `--start commits on ${base}; run the plan on a plan branch (git switch -c ${planBranchOf(task.plan ?? task)}) or pass --force`,
      );
    }
    movable(task);
    if ((task.data.status || 'todo') !== 'in-progress') {
      if (gitRun(['branch', '--show-current']) !== base)
        throw new TaskError(`--start needs ${base} checked out here`);
      cmdStart({ positional: [task.id], flags: { owner: flags.owner ?? branch } });
      gitRun(['add', task.path]);
      gitRun(['commit', '-q', '-m', `tasks: start ${task.id}`, '-m', task.id, '--', task.path]);
    }
  }
  mkdirSync(dirname(dir), { recursive: true });
  gitRun(['worktree', 'add', ...(hasBranch ? [dir, branch] : ['-b', branch, dir, base])]);
  const linker = join(dir, 'packages/repo-skills/scripts/link-skills.mjs');
  if (existsSync(linker)) execFileSync(process.execPath, [linker], { cwd: dir, stdio: 'ignore' });
  console.log(`${task.id}  ${dir}  (branch ${branch} from ${hasBranch ? 'existing branch' : base})`);

  // A list for every worktree, or `{ "*": [...], "<area>": [...] }`: the area's list, else "*".
  const configured = CONFIG.worktreeSetup ?? [];
  const setup = Array.isArray(configured)
    ? configured
    : (configured[task.data.area] ?? configured['*'] ?? []);
  if (flags.setup) {
    for (const cmd of setup) execSync(cmd, { cwd: dir, stdio: ['ignore', 'ignore', 'inherit'] });
    if (setup.length) console.log(`setup done: ${setup.length} command(s)`);
  } else if (setup.length) {
    console.log(`setup (or pass --setup): cd ${dir} && ${setup.join(' && ')}`);
  }
}

/**
 * The brief a worker starts from: self-contained, so it works for a subagent, an Orca worker or a
 * terminal agent with or without the task-run skill, and short, so it costs few tokens. It names
 * the files to read instead of pasting them. The toolchain lines (`toolchain`), the plan branch
 * and mode (plan frontmatter `planBranch`, `mode`) and the area's gate command (`gates`) come from
 * config and the plan, so the coordinator writes no addendum; `--append <file>` adds run notes.
 */
function cmdPrompt({ positional, flags }) {
  const { plans } = loadPlans();
  const task = findTask(plans, positional[0] ?? '');
  if (task.kind !== 'phase') throw new TaskError(`${task.id} is a plan; prompts are per phase`);
  const d = task.data;
  const plan = task.plan;
  const branch = taskBranch(task.id);
  const dir = flags.dir ? resolve(flags.dir) : worktreeOf(branch);
  const planBranch = planBranchOf(plan);
  const sync = flags.sync ?? (plan.data.mode === 'solo' ? 'default' : 'none');
  const syncCmd = CONFIG.syncCommand ?? "the project's sync command";
  const started = (d.status || 'todo') === 'in-progress';
  const isTest = d.area === 'test';
  const reopened = reopenedTest(task);
  const gate = gatesFor(d.area);
  const id = task.id;
  const steps = [];
  const step = (text) => steps.push(`${steps.length + 1}. ${text}`);

  step(
    `Read ${task.rel} (your ticket, Notes included) and the Overview, Design and Decisions of ${plan.rel}. Read other files only when a step needs them; project rules are in ${AGENT_GUIDE}.`,
  );
  if (!started) step(`pnpm task start ${id}`);
  if (d.brainstorm === 'yes')
    step(
      "Before any code, write 2–3 options, their trade-offs and your choice in the ticket's Brainstorm section.",
    );
  if (isTest && reopened) {
    step(
      'The fix phases this one waited for are done: rerun only the tests that failed and the files around them, then the whole suite once.',
    );
  } else if (isTest) {
    step('Write the tests the ticket lists for the whole plan, then run them.');
  } else if (d.fixes) {
    step(
      `Reproduce from the failing test in the ticket's Bug section and fix the implementation code, never the test (a wrong test: say so in Notes and stop).`,
    );
  } else {
    step('Do the Steps. Edit only the files under "Files owned"; anything else goes in Notes.');
  }
  if (isTest) {
    step(
      `A wrong test: fix the test. A bug in implementation code: do not fix it; per bug run pnpm task fix ${id} "<wrong behaviour>" --title "<short>" --area <area> [--model ${MODELS.filter((m) => m !== FIX_MODEL).join('|')} when the fix needs design] --test "<file › name>" --expected "…" --actual "…". A failure from a missing generated file or a service that is not running is environment, not a bug: rebuild it (setup, generate) and rerun before filing anything.`,
    );
  } else if (gate) {
    step(
      `Checks: fast only, all of \`${gate}\` (the ticket's Gates; a subset is not the gates). No tests, build, dev server or e2e.`,
    );
  } else {
    step(`Checks: fast only, the ticket's Gates (${FAST_CHECKS}). No tests, build, dev server or e2e.`);
  }
  if (sync === 'none')
    step(
      `Before closing: read any coordinator message, git merge ${planBranch} (never rebase), re-read the plan's Decisions, and run the checks again.`,
    );
  step(
    `Commit ${COMMIT_FORMAT ? `as \`${COMMIT_FORMAT}\`` : "in the project's format"} with ${id} on its own line, the ticket file included.`,
  );
  step(
    isTest
      ? `All green: pnpm task done ${id} --note "<what was covered>". Fix phases created: the command already set this ticket to blocked. Commit.`
      : `All of the ticket done: pnpm task done ${id} --note "<what shipped>" (add --tokens <n> if your tool shows them) and commit the ticket. Work left, however little: pnpm task status ${id} blocked --note "<what is left>" instead, never done.`,
  );
  step(
    sync === 'none'
      ? `Do not push, sync or merge into another branch: the coordinator merges branch ${branch}. To take newer work from the plan branch: git merge ${planBranch} (origin/${planBranch} when it is pushed), never git rebase (it flattens the plan's merges into your branch).`
      : sync === 'default'
        ? `Sync: ${syncCmd}`
        : `Sync: SYNC_BRANCH=${sync} ${syncCmd}`,
  );
  step(
    `Reply in at most 3 lines: done or blocked (why), commits, anything the coordinator must know. Stuck: pnpm task status ${id} blocked --note "<why>", commit, reply.`,
  );

  let notes = '';
  if (flags.append) {
    const file = resolve(flags.append);
    if (!existsSync(file)) throw new TaskError(`--append: no file ${flags.append}`);
    notes = readFileSync(file, 'utf8').trim();
  }
  const out = [
    `You are the worker for ${id} "${withoutId(d.title)}" (plan ${plan.id} "${withoutId(plan.data.title)}").`,
    `model ${d.model} · area ${d.area} · brainstorm ${d.brainstorm} · priority ${d.priority}`,
    dir
      ? `Work only in ${dir} (branch ${branch}): run every command there.`
      : `Work on branch ${branch} (create it from ${sync === 'none' ? planBranch : "the coordinator's branch"} if missing).`,
    ...(TOOLCHAIN.length ? ['', 'Toolchain:', ...TOOLCHAIN.map((line) => `- ${line}`)] : []),
    '',
    ...steps,
    ...(notes ? ['', 'Run notes from the coordinator:', notes] : []),
  ].join('\n');
  console.log(out);
}

// ── Entry ───────────────────────────────────────────────────────────────────

const COMMANDS = {
  new: [
    cmdNew,
    'new "<title>" [--slug s] [--priority P0-P3] [--specs RULE-1,…] [--owner name] [--dry]',
    `Create a plan: ${PREFIX.toLowerCase()}-NNN-YYMMDD-HHMM-slug/plan.md with the next free number.`,
  ],
  phase: [
    cmdPhase,
    `phase ${PREFIX}-12 "<title>" --area <area> [--model opus|sonnet|haiku] [--brainstorm yes|no] [--slug s] [--priority P1] [--blocked-by ${PREFIX}-12.1] [--specs …] [--dry]`,
    'Add a phase (one worker ticket) to a plan and list it in plan.md.',
  ],
  fix: [
    cmdFix,
    `fix ${PREFIX}-12.5 "<wrong behaviour>" --area <area> [--title "<short>"] [--model ${FIX_MODEL}|…] [--test "…"] [--expected "…"] [--actual "…"] [--dry]`,
    `From a test phase: add a fix phase for a bug in implementation code to its blocked_by (a test phase that has run moves to blocked; a todo one stays todo). Model defaults to ${FIX_MODEL} (fixModel).`,
  ],
  list: [
    cmdList,
    `list [--status s1,s2] [--owner name] [--area <area>] [--plan ${PREFIX}-12] [--all] [--json]`,
    'The board in the terminal: open plans and their phases (--all includes closed ones).',
  ],
  next: [
    cmdNext,
    `next [--plan ${PREFIX}-12[,${PREFIX}-13]] [--area <area>] [--model <model>] [--json]`,
    'Phases ready to take (todo with blockers closed, or a test phase whose fixes are closed), highest priority first.',
  ],
  worktree: [
    cmdWorktree,
    `worktree ${PREFIX}-12.1 [--base <branch>] [--setup] [--start [--force]] [--dir path] | --remove [--force]`,
    `A git worktree on branch task/<id> in ${rel(WORKTREE_ROOT)}/: links the skills, --setup installs, --start marks the phase in progress here and commits that file (refused on ${[...PROTECTED].join('/')} without --force, and when a worktree or branch is left: --remove it first).`,
  ],
  prompt: [
    cmdPrompt,
    `prompt ${PREFIX}-12.1 [--sync none|default|<branch>] [--dir path] [--append notes.md]`,
    'Print the short, self-contained brief for the worker of one phase (subagent, Orca worker or terminal agent): toolchain (config), plan branch and mode (plan frontmatter), the area gate command (config gates), run notes from --append.',
  ],
  show: [cmdShow, `show ${PREFIX}-12.1`, 'Print a task file with its status.'],
  path: [cmdPath, `path ${PREFIX}-12.1`, 'Print a task file path.'],
  start: [
    cmdStart,
    `start ${PREFIX}-12.1 [--owner name] [--note "…"] [--force]`,
    'Take a phase: in-progress, owner (git user.name), branch, started date, log line. Refuses one in progress by another owner (the owner `worktree --start` records is the worktree branch); --force takes over or reopens.',
  ],
  status: [
    cmdStatus,
    `status ${PREFIX}-12.1 <${STATUSES.join('|')}> [--note "why"]`,
    'Move a phase and log it.',
  ],
  done: [
    cmdDone,
    `done ${PREFIX}-12.1 [--note "…"] [--tokens n]`,
    'Close a phase: done, finished date, minutes since start (and tokens when given), log line. Work left is `status blocked`, not done.',
  ],
  set: [
    cmdSet,
    `set ${PREFIX}-12.1 key=value … (${Object.keys(SETTABLE).join(', ')})`,
    'Change frontmatter fields (title also rewrites the heading; phase fields shown in the plan table rewrite its row). Plan only: planBranch, mode (coordinated|solo).',
  ],
  table: [cmdTable, `table ${PREFIX}-12`, "Rewrite the plan's phase table from the phase files."],
  note: [
    cmdNote,
    `note ${PREFIX}-12.3 "<follow-up>" [--from ${PREFIX}-12.1]`,
    "Add a follow-up to a task's Notes (for work not started yet; new work is a new phase or a fix).",
  ],
  decide: [
    cmdDecide,
    `decide ${PREFIX}-12 "<decision>"`,
    "Record a mid-run decision in the plan's Decisions and list the open phases whose workers must hear it.",
  ],
  stats: [
    cmdStats,
    `stats [--plan ${PREFIX}-12[,${PREFIX}-13]] [--json]`,
    'Phases, fix phases, time and tokens by model, area and plan: data for sizing phases and choosing models.',
  ],
  check: [
    cmdCheck,
    'check [--ids] [--ref origin/master]',
    'Validate every task and warn when two phases that can run together own the same file; --ids only looks for duplicate plan and phase numbers (the sync script runs it). With --ref, what is on that ref keeps its number.',
  ],
  renumber: [
    cmdRenumber,
    'renumber <plan folder>[/<phase file>] [--to N]',
    'Move a plan (or one phase) to a free number after a sync race (folder, ids, titles, links).',
  ],
};

function help() {
  console.log(`pnpm task <command>   (ids ${PREFIX}-12 / ${PREFIX}-12.1, files in ${rel(TASKS_DIR)}/)\n`);
  for (const [, usage, what] of Object.values(COMMANDS)) console.log(`  ${usage}\n      ${what}\n`);
  console.log(
    `statuses: ${STATUSES.join(', ')}\nareas:    ${AREAS.join(', ')}\nmodels:   ${MODELS.join(', ')} (default ${DEFAULT_MODEL})\npriority: ${PRIORITIES.join(', ')}`,
  );
}

try {
  const [command, ...rest] = process.argv.slice(2);
  const args = parseArgs(rest);
  if (!command || command === '--help' || command === 'help' || !COMMANDS[command]) {
    if (command && !COMMANDS[command] && command !== '--help' && command !== 'help')
      console.error(`unknown command "${command}"\n`);
    help();
    process.exit(command && !COMMANDS[command] && command !== '--help' && command !== 'help' ? 1 : 0);
  }
  if (args.flags.help) {
    const [, usage, what] = COMMANDS[command];
    console.log(`pnpm task ${usage}\n  ${what}`);
    process.exit(0);
  }
  COMMANDS[command][0](args);
} catch (error) {
  if (error instanceof TaskError) {
    console.error(`task: ${error.message}`);
    process.exit(1);
  }
  throw error;
}
