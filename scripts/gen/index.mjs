#!/usr/bin/env node
/**
 * One generator toolkit for rust, web, mobile and core (engineering.md *Generators*, ENG-510..517).
 *
 *   pnpm gen <target> <args…> [flags]     pnpm gen --help     pnpm gen <target> --help
 *
 * Plain Node ESM, no dependencies of its own (the client targets read apps/rust-api/openapi.yaml). Every target writes files that already pass the gates; `pnpm gen:check` proves it.
 */
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Plan } from './lib/plan.mjs';
import { GenError } from './lib/names.mjs';
import {
  rustComponent,
  rustEvent,
  rustJob,
  rustMigration,
  rustModule,
  rustOperation,
} from './rust/targets.mjs';
import { coreEnum } from './targets/core.mjs';
import { mobileFeature, mobileHook, mobileScreen } from './targets/mobile.mjs';
import { webAdminPage, webComposable, webFeature, webPage } from './targets/web.mjs';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

/** Flags that take no value. */
const BOOLEAN = new Set([
  'dry',
  'dry-run',
  'help',
  'mutation',
  'admin',
  'paged',
  'no-input',
  'no-model',
  'export',
  'no-format',
  'get',
]);

export const TARGETS = {
  'web:page': {
    run: webPage,
    usage: 'web:page <route> [--layout <name>] [--feature <x>] [--title "English title"]',
    example: 'pnpm gen web:page app/settings/badges --layout app --feature settings',
    what: [
      'app/pages/<route>.vue (route only, ENG-460) and app/views/<route>/view.vue, the title key in EN + VI,',
      'the ROUTES entry (page() / pageWith(), ENG-385) and `false` under i18n.pages for app, admin, sign-in and',
      'onboarding routes. Alias: pnpm gen:page.',
    ],
  },
  'web:feature': {
    run: webFeature,
    usage: 'web:feature <name>',
    example: 'pnpm gen web:feature promo-banner',
    what: [
      'app/features/<name>/: index.ts barrel, <name>-types.ts, components/ composables/. Alias: pnpm gen:feature.',
    ],
  },
  'web:admin-page': {
    run: webAdminPage,
    usage: 'web:admin-page <area> [--permission <KEY>] [--icon <LucideName>] [--title "English title"]',
    example: 'pnpm gen web:admin-page badges --permission SUPPORT_READ --icon Award',
    what: [
      'A console area (ENG-384): features/admin-<area>, the page /admin/<area> on the admin layout, title',
      'admin.<area>.title, nav label nav.admin.<key> and an ADMIN_NAV entry guarded by --permission.',
    ],
  },
  'web:composable': {
    run: webComposable,
    usage: 'web:composable <feature> <use-name> [--operation <operationId>] [--get] [--export]',
    example: 'pnpm gen web:composable users use-member --operation member',
    what: [
      'app/features/<feature>/composables/use-<name>.ts (ENG-381, ENG-383). With --operation it calls the',
      'generated service of that operation (apps/rust-api/openapi.yaml, Orval tag module; the tag is added to',
      'orval.config.ts when missing): a GET fills state on mount with refresh() (--get: a one-shot get()), a GET',
      'with first / after is a page with loadMore(), any other method an action returning its failure (ENG-433);',
      'a console area features/admin-* runs admin operations through adminCall (ENG-384). Without it, a minimal',
      'composable. --export adds it to the barrel (only what other folders use, ENG-458).',
    ],
  },
  'mobile:feature': {
    run: mobileFeature,
    usage: 'mobile:feature <name> [--title "English title"]',
    example: 'pnpm gen mobile:feature badges',
    what: [
      'src/features/<name>/: index.ts barrel and i18n/en.ts + vi.ts merged in src/i18n (ENG-493, ENG-494);',
      'screens/, components/ and hooks/ appear when a file is written into them (ENG-376).',
    ],
  },
  'mobile:screen': {
    run: mobileScreen,
    usage: 'mobile:screen <route> [--feature <f>] [--name <screen>] [--title "English title"]',
    example: 'pnpm gen mobile:screen badges/[badgeId] --feature badges',
    what: [
      'A thin route app/<route>.tsx (ENG-490, params as props ENG-491) and the screen',
      'src/features/<f>/screens/<name>-screen.tsx (ENG-492) exported from the barrel, its title in the feature messages,',
      'and a routes entry in src/core/navigation/routes.ts (ENG-108). The feature defaults to the first route segment.',
    ],
  },
  'mobile:hook': {
    run: mobileHook,
    usage: 'mobile:hook <feature> <use-name> [--operation <operationId>] [--export]',
    example: 'pnpm gen mobile:hook users use-member-detail --operation member',
    what: [
      'src/features/<feature>/hooks/use-<name>.ts (ENG-376, ENG-392). With --operation it calls the generated',
      'service of that operation (apps/rust-api/openapi.yaml, Orval tag module; the tag is added to orval.config.ts',
      'when missing): a GET through its React Query hook (data, loading, error, reload), a GET with first / after',
      'as a page (refresh / loadMore), any other method as an action in usePending returning a Result (ENG-370..372).',
      'Without it, a minimal hook. --export lists it in the barrel, only for a hook other features use (ENG-393).',
    ],
  },
  'rust:module': {
    run: rustModule,
    usage: 'rust:module <name>',
    example: 'pnpm gen rust:module badges',
    what: [
      'A Rust module (apps/rust-api, RB-1 Design): crates/modules/<name> (oxb_mod_<name>) with Cargo.toml and the',
      'layers src/{domain,app,infra,http}, `Module::router` and the `// gen:operations` marker in http/mod.rs;',
      'its registration file in oxb_app (modules/<name>.rs), one line in the module list and the dependency in',
      'oxb_app. The name is a folder and the tag: lowercase letters and digits.',
    ],
  },
  'rust:operation': {
    run: rustOperation,
    usage: 'rust:operation <module> <fooBar> <get|post|put|patch|delete> </path>',
    example: 'pnpm gen rust:operation badges createBadge post /badges',
    what: [
      'A use case and its operation (ENG-58..66, ENG-582): app/<foo_bar>.rs (the method on UseCases, its result',
      'and input) and http/<foo_bar>.rs (path / body / output DTOs, #[utoipa::path], handler) listed in',
      'http/mod.rs. The path is relative to /v1 with {camelCase} parameters; get / delete take no body, the',
      'others a JSON body. A staff operation (name starts with admin, ENG-62) lives under /admin/<module>/ with',
      'the admin-<module> tag.',
    ],
  },
  'rust:job': {
    run: rustJob,
    usage: 'rust:job <module> <job-name> [--cron "<5-field spec>"]',
    example: 'pnpm gen rust:job badges send-digest',
    what: [
      'A queue job (ENG-482..486): <module>.<job-name> and its payload in domain/jobs.rs, app/<job_name>_job.rs',
      '(enqueue_<name> with a dedupe id, run_<name>) and the handler bound at the `// gen:jobs` marker of',
      'Module::jobs (added when missing). --cron schedules it (UTC) instead of a payload and an enqueue.',
    ],
  },
  'rust:event': {
    run: rustEvent,
    usage: 'rust:event <module> <pastTenseCamel> [--listen <module>]',
    example: 'pnpm gen rust:event badges badgeAwarded --listen notifications',
    what: [
      'A domain event (ENG-91): the topic <module>.<name> and its payload in crates/modules/<module>_port',
      "(created with the first event), publish_<name> on UseCases (the outbox, in the caller's transaction).",
      '--listen <m> adds on_<name> to module <m> and registers it with `listen` at its `// gen:jobs` marker.',
    ],
  },
  'rust:component': {
    run: rustComponent,
    usage: 'rust:component <name> <driver>',
    example: 'pnpm gen rust:component search memory',
    what: [
      'An infra component (ENG-587): crates/infra/<name> (oxb_infra_<name>): the trait, its error, the driver',
      'behind a cargo feature and the `contract` suite every driver passes. An existing component gets only',
      'the new driver.',
    ],
  },
  'rust:migration': {
    run: rustMigration,
    usage: 'rust:migration <module> <what_snake>',
    example: 'pnpm gen rust:migration badges add_badge_level',
    what: [
      'A sqlx migration (ENG-400, check:migrations): apps/rust-api/migrations/<YYYYMMDDHHMMSS>_<module>_<what>.sql,',
      'forward only, with a timestamp no other file uses; `pnpm --filter rust-api db:migrate` applies it.',
    ],
  },
  'core:enum': {
    run: coreEnum,
    usage: 'core:enum <Name> [--values A,B,C] [--area <file>] [--description "…"]',
    example: 'pnpm gen core:enum BadgeKind --values GOLD,SILVER --area badge',
    what: [
      'A value set clients need (ENG-104, ENG-127): packages/core/src/enums/<area>.enum.ts (+ enums/index.ts)',
      'and its Rust mirror with the same strings (check:enums, ENG-574).',
    ],
  },
};

export function parseArgs(argv) {
  const positional = [];
  const flags = {};
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (!arg.startsWith('--')) positional.push(arg);
    else if (arg.includes('=')) flags[arg.slice(2, arg.indexOf('='))] = arg.slice(arg.indexOf('=') + 1);
    else if (BOOLEAN.has(arg.slice(2))) flags[arg.slice(2)] = true;
    else {
      const value = argv[++i];
      if (value === undefined || value.startsWith('--')) throw new GenError(`${arg} needs a value`);
      flags[arg.slice(2)] = value;
    }
  }
  return { positional, flags };
}

function help(target) {
  if (target) {
    const t = TARGETS[target];
    console.log(`pnpm gen ${t.usage}\n\n  ${t.what.join('\n  ')}\n\n  e.g. ${t.example}`);
    return;
  }
  console.log(`pnpm gen <target> <args…> [flags]   — new building blocks that already pass the structure gates (ENG-510)

Common flags: --dry (print the plan, write nothing), --no-format (skip Prettier on the touched files),
--help (this text, or one target's). Existing files are never overwritten; registries, barrels and
config are edited idempotently, so a rerun adds nothing twice.

Targets:`);
  const width = Math.max(...Object.keys(TARGETS).map((k) => k.length));
  for (const [name, t] of Object.entries(TARGETS)) {
    console.log(`\n  ${name.padEnd(width)}  ${t.usage.slice(name.length + 1)}`);
    for (const line of t.what) console.log(`  ${' '.repeat(width)}  ${line}`);
    console.log(`  ${' '.repeat(width)}  e.g. ${t.example}`);
  }
  console.log(`
Aliases: pnpm gen:page = gen web:page, pnpm gen:feature = gen web:feature.
Self-check: pnpm gen:check generates one sample of every target in a throwaway worktree, runs the
gates and removes it (minutes; run it after changing a template or a structure rule, not in typecheck:all).
Each target prints its follow-up steps (migration, openapi, api:generate, spec lines) under "next:".`);
}

export function run(argv, { root = REPO_ROOT } = {}) {
  const [target, ...rest] = argv;
  const { positional, flags } = parseArgs(rest);
  if (!target || target === '--help' || target === '-h' || target === 'help') return help();
  if (!TARGETS[target]) throw new GenError(`unknown target "${target}". pnpm gen --help lists them.`);
  if (flags.help) return help(target);
  const plan = new Plan(flags.root ? resolve(flags.root) : root, {
    dry: Boolean(flags.dry || flags['dry-run']),
    format: !flags['no-format'],
  });
  TARGETS[target].run(plan, positional, flags);
  return plan.commit();
}

if (resolve(process.argv[1] ?? '') === fileURLToPath(import.meta.url)) {
  try {
    run(process.argv.slice(2));
  } catch (error) {
    if (!(error instanceof GenError)) throw error;
    console.error(`gen: ${error.message}`);
    process.exit(1);
  }
}
