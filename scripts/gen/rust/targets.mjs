/**
 * Rust API targets (apps/rust-api, RB-1 Design, ENG-580..598): a module in the shape of
 * `oxb_mod_appconfig` (the reference, RB-1.16) registered in `oxb_app` with one line, a use case +
 * axum/utoipa operation pair, a queue job, a domain event (outbox, with its `_port` DTO), and an
 * infra component with a driver and the suite its drivers share. Every file passes `check:structure`,
 * clippy and `cargo fmt --check` as written (rustfmt runs on what a target touches).
 *
 * Modules carry two markers the targets edit: `// gen:operations` in `http/mod.rs` and
 * `// gen:jobs` in the module's `Module::jobs`. A module written by hand gets them by hand.
 */
import { readdirSync } from 'node:fs';
import { GenError, camel, pascal, snake, upperSnake } from '../lib/names.mjs';
import { templates } from './templates.mjs';

const RUST = 'apps/rust-api';
const CRATES = `${RUST}/crates`;
const MODULES = `${CRATES}/modules`;
const INFRA = `${CRATES}/infra`;
const APP = `${CRATES}/app`;
const MIGRATIONS = `${RUST}/migrations`;
/** A module folder: lowercase letters and digits, as the Go packages (the tag, the job lane, ENG-588). */
const MOD_NAME = /^[a-z][a-z0-9]*$/;
const SNAKE = /^[a-z][a-z0-9]*(_[a-z0-9]+)*$/;
const CAMEL_NAME = /^[a-z][a-zA-Z0-9]*$/;
const KEBAB_NAME = /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/;
const METHODS = ['get', 'post', 'put', 'patch', 'delete'];

const modName = (m) => {
  if (!m || !MOD_NAME.test(m))
    throw new GenError(`module is lowercase letters and digits (e.g. badges), got "${m ?? ''}"`);
  return m;
};
const libOf = (m) => `${MODULES}/${m}/src/lib.rs`;
function existingModule(plan, m) {
  modName(m);
  if (!plan.exists(libOf(m))) throw new GenError(`module "${m}" not found: pnpm gen rust:module ${m}`);
  return m;
}

// --------------------------------------------------------------- text edits

/** Inserts `line` after the last line matching `re`; `fallback(text)` when none matches. */
function afterLast(text, re, line, fallback) {
  const lines = text.split('\n');
  let at = -1;
  lines.forEach((l, i) => {
    if (re.test(l)) at = i;
  });
  if (at === -1) return fallback(text);
  lines.splice(at + 1, 0, line);
  return lines.join('\n');
}

/** Adds `mod x;` (or `pub mod x;`) next to the other module declarations, once. */
function addMod(text, decl, beforeAnchor) {
  if (text.split('\n').some((l) => l.trim() === decl)) return text;
  return afterLast(text, /^(pub )?mod \w+;$/, decl, (t) => {
    if (beforeAnchor === null) return `${t.replace(/\s*$/, '')}\n\n${decl}\n`;
    const i = t.indexOf(beforeAnchor);
    if (i === -1) throw new GenError(`no "${beforeAnchor}" to place "${decl}" before`);
    return `${t.slice(0, i)}${decl}\n\n${t.slice(i)}`;
  });
}

/** Adds `line` to the `[dependencies]` table of a Cargo.toml, once (after the last line `after` matches). */
function addDep(plan, rel, line, after = null) {
  const name = line.split(/\s*=/)[0];
  plan.edit(rel, (text) => {
    if (text.split('\n').some((l) => l.startsWith(`${name} =`) || l.startsWith(`${name}.`))) return text;
    const section = text.indexOf('[dependencies]');
    if (section === -1) throw new GenError(`${rel} has no [dependencies]`);
    const end = text.indexOf('\n[', section + 1);
    const cut = end === -1 ? text.length : end + 1;
    if (after) {
      // only within [dependencies]: a matching line under [dev-dependencies] is no anchor
      const next = afterLast(text.slice(0, cut), after, line, () => null);
      if (next) return `${next}${text.slice(cut)}`;
    }
    return `${text.slice(0, cut).replace(/\s*$/, '')}\n${line}\n${text.slice(cut)}`;
  });
}

// ------------------------------------------------------------------ module

/**
 * `rust:module <name>`: crates/modules/<name> in the layers of RB-1 Design (domain, app, infra, http),
 * its registration file in oxb_app and the one line in the module list.
 */
export function rustModule(plan, [m]) {
  modName(m);
  const dir = `${MODULES}/${m}`;
  if (plan.exists(`${dir}/Cargo.toml`)) throw new GenError(`${dir} already exists; nothing written`);
  const P = pascal(m);
  plan.createNew(`${dir}/Cargo.toml`, templates.moduleCargo(m));
  plan.createNew(`${dir}/src/lib.rs`, templates.moduleLib(m, P));
  plan.createNew(`${dir}/src/domain/mod.rs`, templates.domainMod(m));
  plan.createNew(`${dir}/src/app/mod.rs`, templates.appMod(m));
  plan.createNew(`${dir}/src/infra/mod.rs`, templates.infraMod());
  plan.createNew(`${dir}/src/http/mod.rs`, templates.httpMod(m));
  plan.createNew(`${APP}/src/modules/${m}.rs`, templates.registration(m, P));
  plan.edit(`${APP}/src/modules/mod.rs`, (text) => {
    if (new RegExp(`\\b${m}::module\\(deps\\)`).test(text)) return text;
    const withMod = addMod(text, `mod ${m};`, 'use oxb_kernel_platform');
    const list = withMod.match(/vec!\[([^\]]*)\]/);
    if (!list) throw new GenError(`no vec![…] module list in ${APP}/src/modules/mod.rs`);
    const items = list[1].trim().replace(/,$/, '');
    return withMod.replace(list[0], `vec![${items ? `${items}, ` : ''}${m}::module(deps)]`);
  });
  addDep(plan, `${APP}/Cargo.toml`, `oxb_mod_${m} = { path = "../modules/${m}" }`, /^oxb_mod_\w+ =/);
  plan.next(
    'cargo check (updates Cargo.lock; commit it) and write the spec lines the module needs (ENG-531)',
  );
  plan.next(`add operations with pnpm gen rust:operation ${m} <operationId> <method> </path>`);
}

// --------------------------------------------------------------- operation

/**
 * `rust:operation <module> <fooBar> <method> </path>`: app/<foo_bar>.rs (the use case) and
 * http/<foo_bar>.rs (handler, DTOs, `#[utoipa::path]`) listed in `http/mod.rs` (ENG-58..66, ENG-582).
 * A staff operation (name starts with `admin`, ENG-62) lives under /admin and carries `admin-<module>`.
 */
export function rustOperation(plan, [m, op, method, path]) {
  existingModule(plan, m);
  if (!op || !CAMEL_NAME.test(op))
    throw new GenError(`operationId is camelCase (e.g. awardBadge), got "${op ?? ''}"`);
  if (!METHODS.includes(method ?? ''))
    throw new GenError(`method is one of ${METHODS.join(', ')}, got "${method ?? ''}"`);
  if (!path || !/^\/[a-z0-9{}\-/A-Z]*$/.test(path) || path.startsWith('/v1') || path.endsWith('/'))
    throw new GenError(
      `path is relative to /v1, kebab-case segments and {camelCase} params (e.g. /badges/{id}), got "${path ?? ''}"`,
    );
  const segments = path.split('/').slice(1);
  for (const s of segments)
    if (!/^(\{[a-z][a-zA-Z0-9]*\}|[a-z][a-z0-9]*(-[a-z0-9]+)*)$/.test(s))
      throw new GenError(`path segment "${s}" is kebab-case or a {camelCase} parameter`);
  const admin = op.startsWith('admin');
  if (admin !== (segments[0] === 'admin'))
    throw new GenError('a staff operation (name starts with admin) lives under /admin, and only it (ENG-62)');
  const s = snake(op);
  const files = {
    http: `${MODULES}/${m}/src/http/${s}.rs`,
    app: `${MODULES}/${m}/src/app/${s}.rs`,
  };
  for (const f of Object.values(files))
    if (plan.exists(f)) throw new GenError(`${f} already exists; nothing written`);
  const params = segments.filter((x) => x.startsWith('{')).map((x) => x.slice(1, -1));
  const spec = {
    m,
    op,
    s,
    P: pascal(op),
    method,
    path,
    params,
    body: method !== 'get' && method !== 'delete',
    tag: admin ? `admin-${m}` : m,
  };
  plan.createNew(files.app, templates.operationApp(spec));
  plan.createNew(files.http, templates.operationHttp(spec));
  plan.edit(`${MODULES}/${m}/src/app/mod.rs`, (t) => {
    const out = addMod(t, `mod ${s};`, 'use std::sync::Arc;');
    return addUse(out, `pub use ${s}::{${spec.P}${spec.body ? `, ${spec.P}Input` : ''}};`);
  });
  plan.edit(`${MODULES}/${m}/src/http/mod.rs`, (t) => {
    let out = addMod(t, `mod ${s};`, 'use std::sync::Arc;');
    out = out.replace(
      'use oxb_kernel_http::{ModuleRouter, OpenApiRouter};',
      'use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};',
    );
    const line = `        .routes(routes!(${s}::${s}))\n`;
    if (out.includes(line)) return out;
    if (!out.includes('        // gen:operations\n'))
      throw new GenError(`no "// gen:operations" marker in ${MODULES}/${m}/src/http/mod.rs`);
    return out.replace('        // gen:operations\n', `${line}        // gen:operations\n`);
  });
  plan.next(`write ${s} in app/${s}.rs (it answers NOT_FOUND until then) and its spec lines (ENG-531)`);
  if (admin)
    plan.next(
      'a staff operation needs the admin guard and RequirePermission once the auth module lands (ENG-62)',
    );
  plan.next(
    `mirror the operation in apps/rust-api for the contract (ENG-592), then pnpm check:rust-contract`,
  );
}

/** Appends a `pub use` after the last `pub use`, or after the last `mod` line. */
function addUse(text, line) {
  if (text.split('\n').some((l) => l.trim() === line)) return text;
  return afterLast(text, /^pub use /, line, (t) =>
    afterLast(t, /^(pub )?mod \w+;$/, `\n${line}`, () => `${t}\n${line}\n`),
  );
}

// --------------------------------------------------------------------- job

/** Makes sure the module has `Module::jobs` with the `// gen:jobs` marker. */
function ensureJobs(plan, m) {
  plan.edit(libOf(m), (text) => {
    if (text.includes('fn jobs(')) return text;
    let out = text.replace(
      'use oxb_kernel_platform::{Deps, Module, ModuleRouter};',
      'use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};',
    );
    const router = out.match(/    fn router\(&self\) -> ModuleRouter \{\n[^}]*\}\n/);
    if (out === text || !router)
      throw new GenError(
        `${libOf(m)} does not have the generated shape (use oxb_kernel_platform line, fn router)`,
      );
    return out.replace(router[0], () => `${router[0]}\n${templates.jobsFn}`);
  });
}

/** Inserts `code` (a registration) before the `// gen:jobs` marker of the module's `jobs`. */
function registerJob(plan, m, code, imports, usesOutbox) {
  ensureJobs(plan, m);
  plan.edit(libOf(m), (text) => {
    if (!text.includes('        // gen:jobs\n')) throw new GenError(`no "// gen:jobs" marker in ${libOf(m)}`);
    let out = text.replace('_jobs: &mut JobRegistry', 'jobs: &mut JobRegistry');
    if (usesOutbox) out = out.replace('_outbox: &dyn EventRouter', 'outbox: &dyn EventRouter');
    out = out.replace('        // gen:jobs\n', `${code}\n        // gen:jobs\n`);
    for (const line of imports) if (!out.includes(line)) out = addUseStmt(out, line);
    return out;
  });
}

/** A `use` statement after the last top-level `use` of a file. */
function addUseStmt(text, line) {
  return afterLast(text, /^use /, line, () => {
    throw new GenError('no use statement to place an import after');
  });
}

/**
 * `rust:job <module> <job-name> [--cron "<5-field spec>"]`: `<module>.<job-name>` (ENG-588):
 * the name (and payload) in domain/jobs.rs, app/<job_name>_job.rs (enqueue with a dedupe id and
 * the run) and the handler bound at the `// gen:jobs` marker; --cron schedules it (UTC) instead.
 */
export function rustJob(plan, [m, job], flags) {
  existingModule(plan, m);
  if (!job || !KEBAB_NAME.test(job))
    throw new GenError(`job name is kebab-case (e.g. send-digest), got "${job ?? ''}"`);
  const cron = flags.cron;
  if (cron !== undefined && String(cron).trim().split(/\s+/).length !== 5)
    throw new GenError(`--cron is a 5-field spec in UTC (e.g. "0 3 * * *"), got "${cron}"`);
  const s = snake(job);
  const file = `${MODULES}/${m}/src/app/${s}_job.rs`;
  if (plan.exists(file)) throw new GenError(`${file} already exists; nothing written`);
  const spec = {
    m,
    job,
    s,
    P: pascal(job),
    C: upperSnake(job),
    cron: cron === undefined ? null : String(cron).trim(),
  };
  plan.createNew(file, templates.jobApp(spec));
  const domain = `${MODULES}/${m}/src/domain/jobs.rs`;
  if (!plan.exists(domain)) plan.create(domain, templates.jobsDomainHead(m));
  plan.edit(domain, (t) => {
    let out = t;
    if (!spec.cron && !out.includes('use serde::'))
      out = out.replace(/^((?:\/\/!.*\n)+)/, '$1\nuse serde::{Deserialize, Serialize};\n');
    return `${out.replace(/\s*$/, '')}\n\n${templates.jobDomain(spec)}`;
  });
  plan.edit(`${MODULES}/${m}/src/domain/mod.rs`, (t) => addMod(t, 'pub mod jobs;', null));
  plan.edit(`${MODULES}/${m}/src/app/mod.rs`, (t) => addMod(t, `mod ${s}_job;`, 'use std::sync::Arc;'));
  const imports = [
    'use oxb_infra_queue::HandlerOptions;',
    `use crate::domain::jobs::${spec.cron ? spec.C : `{${spec.C}, ${spec.P}Payload}`};`,
  ];
  registerJob(plan, m, templates.jobRegistration(spec), imports, false);
  plan.next(`write run_${s} in app/${s}_job.rs; call enqueue_${s} from the use case that triggers it`);
  plan.next('the job name and its payload (ids, not entities, ENG-588) go in the module spec (ENG-531)');
}

// ------------------------------------------------------------------- event

/**
 * `rust:event <module> <pastTenseCamel> [--listen <module>]`: a domain event (ENG-589): the topic
 * `<module>.<name>` and its payload in `oxb_mod_<module>_port` (created with the first event),
 * `publish_<name>` on the use cases (the outbox, in the caller's transaction, ENG-589). --listen
 * adds `on_<name>` to the listener module and registers it with `listen` at `// gen:jobs`.
 */
export function rustEvent(plan, [m, name], flags) {
  existingModule(plan, m);
  if (!name || !CAMEL_NAME.test(name))
    throw new GenError(`event name is camelCase past tense (e.g. badgeAwarded), got "${name ?? ''}"`);
  const listener = flags.listen === undefined ? null : existingModule(plan, flags.listen);
  const s = snake(name);
  const spec = { m, name, s, P: pascal(name), C: upperSnake(name), topic: `${m}.${camel(name)}` };
  const portDir = `${MODULES}/${m}_port`;
  const portLib = `${portDir}/src/lib.rs`;
  if (plan.exists(portLib) && new RegExp(`pub const ${spec.C}\\b`).test(plan.read(portLib)))
    throw new GenError(`event ${spec.topic} already exists in ${portLib}; nothing written`);
  if (!plan.exists(portLib)) {
    plan.createNew(`${portDir}/Cargo.toml`, templates.portCargo(m));
    plan.createNew(portLib, templates.portLib(m));
  }
  plan.edit(portLib, (t) => `${t.replace(/\s*$/, '')}\n\n${templates.portEvent(spec)}`);
  const file = `${MODULES}/${m}/src/app/publish_${s}.rs`;
  plan.createNew(file, templates.eventPublish(spec));
  plan.edit(`${MODULES}/${m}/src/app/mod.rs`, (t) => addMod(t, `mod publish_${s};`, 'use std::sync::Arc;'));
  addDep(plan, `${MODULES}/${m}/Cargo.toml`, `oxb_mod_${m}_port = { path = "../${m}_port" }`);
  if (listener) {
    const lf = `${MODULES}/${listener}/src/app/on_${s}.rs`;
    plan.createNew(lf, templates.eventListen(spec));
    plan.edit(`${MODULES}/${listener}/src/app/mod.rs`, (t) =>
      addMod(t, `mod on_${s};`, 'use std::sync::Arc;'),
    );
    addDep(plan, `${MODULES}/${listener}/Cargo.toml`, `oxb_mod_${m}_port = { path = "../${m}_port" }`);
    registerJob(
      plan,
      listener,
      templates.eventRegistration(spec),
      ['use oxb_infra_events::listen;', `use oxb_mod_${m}_port::{${spec.C}, ${spec.P}};`],
      true,
    );
  }
  plan.next(
    `call publish_${s} inside the transaction that causes the event (ENG-589); the payload is ids, not entities`,
  );
  plan.next(
    `the listener must be idempotent: delivery is at least once (ENG-589); document ${spec.topic} in the module spec (ENG-531)`,
  );
  plan.next('cargo check (updates Cargo.lock; commit it)');
}

// --------------------------------------------------------------- component

/**
 * `rust:component <name> <driver>`: crates/infra/<name> (oxb_infra_<name>, ENG-587): the trait, its
 * error, the driver behind a cargo feature and the `contract` suite every driver passes. An existing
 * component gets only the new driver.
 */
export function rustComponent(plan, [name, driver]) {
  if (!name || !SNAKE.test(name))
    throw new GenError(`component is snake_case (e.g. search), got "${name ?? ''}"`);
  if (!driver || !SNAKE.test(driver))
    throw new GenError(`driver is snake_case (e.g. memory), got "${driver ?? ''}"`);
  const dir = `${INFRA}/${name}`;
  const spec = { name, driver, P: pascal(name), D: pascal(driver) };
  if (plan.exists(`${dir}/Cargo.toml`)) {
    if (plan.exists(`${dir}/src/${driver}.rs`))
      throw new GenError(`${dir}/src/${driver}.rs already exists; nothing written`);
    plan.createNew(`${dir}/src/${driver}.rs`, templates.driverFile(spec));
    plan.edit(`${dir}/Cargo.toml`, (t) => {
      if (new RegExp(`^${driver} = `, 'm').test(t)) return t;
      const lines = t.split('\n');
      const start = lines.indexOf('[features]');
      if (start === -1) throw new GenError(`${dir}/Cargo.toml has no [features]`);
      let end = start + 1;
      while (end < lines.length && !lines[end].startsWith('[')) end++;
      while (lines[end - 1].trim() === '') end--;
      lines.splice(end, 0, `${driver} = []`);
      return lines.join('\n');
    });
    plan.edit(`${dir}/src/lib.rs`, (t) => {
      const decl = `#[cfg(feature = "${driver}")]\npub mod ${driver};`;
      if (t.includes(decl)) return t;
      return afterLast(t, /^pub mod \w+;$/, decl, () => {
        throw new GenError(`${dir}/src/lib.rs has no pub mod to place the driver after`);
      });
    });
  } else {
    plan.createNew(`${dir}/Cargo.toml`, templates.componentCargo(spec));
    plan.createNew(`${dir}/src/lib.rs`, templates.componentLib(spec));
    plan.createNew(`${dir}/src/${driver}.rs`, templates.driverFile(spec));
    plan.createNew(`${dir}/src/contract.rs`, templates.componentContract(spec));
  }
  plan.next(
    'a component the modules use is a field of Deps in kernel/platform and built in oxb_app drivers (ENG-587): add it there',
  );
  plan.next(
    'cargo check (updates Cargo.lock; commit it); run the contract suite from the driver (RB-1.20 shape)',
  );
}

// --------------------------------------------------------------- migration

/** `<YYYYMMDDHHMMSS>` in UTC, one second past the newest file when the clock is behind it. */
function nextStamp(plan) {
  const now = new Date();
  const pad = (n) => String(n).padStart(2, '0');
  let stamp = `${now.getUTCFullYear()}${pad(now.getUTCMonth() + 1)}${pad(now.getUTCDate())}${pad(now.getUTCHours())}${pad(now.getUTCMinutes())}${pad(now.getUTCSeconds())}`;
  const taken = new Set([
    ...readdirSync(plan.abs(MIGRATIONS)).map((f) => f.slice(0, 14)),
    ...[...plan.pending.keys()]
      .filter((k) => k.startsWith(`${MIGRATIONS}/`))
      .map((k) => k.slice(MIGRATIONS.length + 1, MIGRATIONS.length + 15)),
  ]);
  const newest = [...taken].sort().at(-1);
  if (newest && stamp <= newest) stamp = String(BigInt(newest) + 1n);
  while (taken.has(stamp)) stamp = String(BigInt(stamp) + 1n);
  return stamp;
}

/**
 * `rust:migration <module> <what>`: `apps/rust-api/migrations/<YYYYMMDDHHMMSS>_<module>_<what>.sql`,
 * a forward-only sqlx migration (ENG-400, check:migrations) embedded by `oxb_kernel_db::MIGRATOR`.
 */
export function rustMigration(plan, [m, what]) {
  if (!m || !MOD_NAME.test(m))
    throw new GenError(`module is lowercase letters and digits (e.g. badges), got "${m ?? ''}"`);
  if (!what || !SNAKE.test(what))
    throw new GenError(`<what> is snake_case (e.g. add_badge_level), got "${what ?? ''}"`);
  const existing = readdirSync(plan.abs(MIGRATIONS)).find((f) => f.endsWith(`_${m}_${what}.sql`));
  if (existing) throw new GenError(`${MIGRATIONS}/${existing} already exists; nothing written`);
  const file = `${MIGRATIONS}/${nextStamp(plan)}_${m}_${what}.sql`;
  plan.createNew(file, templates.migration({ m, what }));
  plan.next(`pnpm --filter rust-api db:migrate   (applies ${file.slice(RUST.length + 1)})`);
  plan.next(
    'a table with a member-id column goes in crates/modules/users/src/domain/registry.rs (check:user-data, ENG-129)',
  );
}
