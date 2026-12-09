# Workflow

How to take a task from start to commit in this repo. The rules are in
`apps/specs/specs/boilerplate/engineering.md` *Workflow* (ENG-530..539); this page is the order and
the commands. Where code goes in each app: [`rust-api-architecture.md`](rust-api-architecture.md),
[`web-architecture.md`](web-architecture.md), [`mobile-architecture.md`](mobile-architecture.md).

## 1. Toolchain and setup (ENG-530)

- Node 24 (`engines.node` is `>=24`; `.nvmrc` pins the tested 24.22, ENG-530, ENG-558) and pnpm 10
  (`packageManager` in the root `package.json`). If the shell's default Node is older, put a v24
  first on `PATH`: `nvm use` / `fnm use` read `.nvmrc`; without admin rights, unpack the portable
  Node 24 archive for your OS and put its folder first on `PATH`. `engine-strict` rejects Node < 24.
- Run `corepack enable` once per machine so `pnpm` is the version `packageManager` pins; another
  pnpm rewrites `pnpm-lock.yaml` (ENG-557). `pnpm run setup` stops and says so when it differs.
- Files are LF on every OS (`.gitattributes`, ENG-556); on Windows keep `core.autocrlf` as it is,
  the attribute wins.
- A fresh machine: `pnpm run setup` (env files, dev containers, install, `pnpm generate`, sqlx
  migrations, seed; see the root `README.md`).
- After every pull, rebase or branch switch:

  ```sh
  pnpm install        # when pnpm-lock.yaml changed
  pnpm generate       # core + email dist, mail templates, openapi.yaml, web + mobile Orval
  ```

  The typechecks read `@repo/core` and `@repo/email` from their `dist`, the clients need
  `apps/rust-api/openapi.yaml` and their Orval output, and the mailer needs the exported templates;
  none of it is committed (ENG-545), and a stale one shows up as hundreds of unrelated type errors
  or a mail send that answers 500. Rust stable through
  rustup (`apps/rust-api/rust-toolchain.toml`) builds the API, and on a machine with several
  worktrees `export CARGO_TARGET_DIR="$HOME/.cache/rust-ts-target"` shares one target folder.

## 2. Plan or pick up a task (ENG-538, ENG-539)

Tasks are markdown files in `apps/specs/specs/tasks/`: a plan folder per piece of work
(`rb-012-261027-1430-reminders/plan.md`, `RB-12`) and one phase file per worker ticket
(`phase-01-api-schema.md`, `RB-12.1`). Agents use the skills `task-plan`, `task-run` and
`task-coordinate` (`pnpm skills:link` once per clone); `pnpm task --help` lists every command.

```sh
pnpm task list                                  # the board; also /tasks in the spec hub
pnpm task next                                  # phases ready to take
pnpm task start RB-12.1                         # in-progress, owner, branch
pnpm task done RB-12.1 --note "what shipped"
```

- A new plan is committed alone (`tasks: plan <title>`, then `RB-12` on its own line) and synced
  before any code, so its number is claimed on `master`.
- Phases implement and run only the fast gates (§5), never tests; the last phase is one
  `--area test` phase blocked by all of them (ENG-441). Each bug it finds in implementation code
  becomes a fix phase (`pnpm task fix`) that it waits for, then it reruns what failed.
- A phase with `brainstorm: yes` starts by writing options and a decision in its *Brainstorm*
  section; `model` is the model its worker runs on. Commit the phase file with the code it
  describes.
- A whole plan with parallel workers (`task-coordinate`): on a plan branch `plan/bp-12`, per phase
  `pnpm task worktree RB-12.1 --setup --start` (a worktree in the gitignored `.worktrees/`, branch
  `task/bp-12-1`) and `pnpm task prompt RB-12.1` (the worker's brief). The coordinator merges each
  branch with `--no-ff` after every reply and finishes with one PR from the plan branch, not
  `scripts/worker-sync.sh`; its workers update with `git merge`, never a rebase (§7, ENG-560).

## 3. Spec first (ENG-531)

1. Find the rule in `apps/specs/specs/boilerplate/` (start at `_index.md`). Engineering rules are in
   `engineering.md`.
2. If the change adds behaviour the spec does not describe, write the rule first, in the same
   commit as the code. A new rule takes the next free ID of its section (`_index.md` *Spec
   conventions*); never renumber or reuse one, a withdrawn one included (ENG-540). A new spec file
   declares its rule prefix in its front-matter (`prefixes`, `covers`), which is its spec-map row
   (ENG-541).
3. `pnpm lint:spec` must pass: 0 duplicate definitions, prefix errors and reused withdrawn IDs
   (ENG-92..94, ENG-540).
4. Code cites the rule IDs it implements (`// MAT-61`, `(ENG-473)`).

## 4. Generators first (ENG-510)

A building block a generator covers is generated, never hand-written or copied from a neighbour:

```sh
pnpm gen --help                 # every target with an example
pnpm gen <target> --help        # one target
pnpm gen <target> <args> --dry  # the plan, nothing written
```

Targets: `web:page` (`pnpm gen:page`), `web:feature` (`pnpm gen:feature`), `web:admin-page`,
`web:composable`, `rust:module`, `rust:operation`, `rust:job`, `rust:event`, `rust:component`,
`rust:migration`, `mobile:feature`, `mobile:screen`, `mobile:hook`, `core:enum`.
A client call starts from the API operation: write it (`pnpm gen rust:operation`), `pnpm --filter rust-api
openapi`, `pnpm generate` (Orval), then `pnpm gen web:composable <feature> <use-name> --operation
<operationId>` or `pnpm gen mobile:hook <feature> <use-name> --operation <operationId>`. Run the
follow-ups each one prints under `next:` (migration, openapi, `api:generate`, spec lines), then replace the `TODO: spec reference`
comments. A change to a generator, a structure gate or a rule a template follows also passes
`pnpm gen:check` (ENG-516, ENG-517).

## 5. Gates before a commit (ENG-532)

Always:

```sh
pnpm format && pnpm format:check
```

Markdown is excluded from Prettier (`.prettierignore`: it breaks spec tables): format `.md` by
hand. `format:check` never reads a `.md` file, so it is no gate for a spec or docs change: those
pass `pnpm lint:spec` and `pnpm check:docs` (ENG-532).

Then the typecheck of each app you touched, and `pnpm typecheck:all` before you sync:

| Touched | Command |
|---|---|
| `apps/rust-api` | `pnpm gates:rust` (`check:rust`: fmt, clippy, check, structure; `lint:names`; `format:check`), plus `pnpm --filter rust-api check:enums` and `check:schema-names` when an operation or enum changes, and `pnpm check:migrations` when the schema changes (ENG-594) |
| `apps/web` | `pnpm --filter web check-types` (runs `check:api:web` and `check:web-structure` first, ENG-386, ENG-463), `pnpm check:api:web` |
| `apps/mobile` | `pnpm --filter mobile typecheck`, `pnpm check:api:mobile`, `pnpm --filter mobile check:structure`, `pnpm --filter mobile lint:unused` |
| `packages/email` | `pnpm --filter @repo/email check-types` |
| everything | `pnpm typecheck:all` (builds `@repo/core` first; adds `check:lockfile`, `check:rust`, `check:i18n`, both `check:api:*`, ENG-550..552) |

A ticket's *Gates* line names one bundle per area, which is the whole gate, never a subset: `pnpm
gates:rust`, `gates:web`, `gates:mobile`, `gates:core`, `gates:email`, `gates:spec`, `gates:docs`
(`check:docs` and `lint:spec`), `gates:infra` (`gen:check`, `lint:names`, `format:check`, `task check`).

And when the change:

| Change | Command |
|---|---|
| adds or renames files | `pnpm lint:names` |
| touches UI text | `pnpm check:i18n` (a literal `@` in a web message is `{'@'}`, ENG-87) |
| edits spec rules | `pnpm lint:spec` |
| edits docs | `pnpm check:docs` |
| adds a table with a member id | `pnpm --filter rust-api check:user-data` (list it in `crates/modules/users/src/domain/registry.rs`) |
| changes the schema | `pnpm gen rust:migration <module> <what>`, fill it in, `pnpm --filter rust-api db:migrate`, commit the file (ENG-400), `pnpm check:migrations` (ENG-550) |
| adds or changes an operation or a core enum | `pnpm --filter rust-api check:schema-names`, `pnpm --filter rust-api check:enums`, then `pnpm generate` |
| edits a `package.json` | `pnpm install`, commit `pnpm-lock.yaml`, `pnpm check:lockfile` (ENG-551) |
| edits a generator or gate | `pnpm gen:check` |
| edits task files | `pnpm task check` |

No `build`, no dev server and no tests in feature work; tests run only in test tickets
(`pnpm verify`; ENG-440, ENG-441). A web smoke of every page
(member OTP and admin TOTP sign-in) is `pnpm e2e:web`; prerequisites in `scripts/e2e-web/README.md`.

## 6. Commit (ENG-533)

```
api(chats): open a conversation once per pair

RB-12.1
```

- `<area>: <what>`, area = app and module (`api(chats)`, `web(admin-users)`, `mobile(settings)`,
  `spec(engineering)`, `docs`, `scripts(gen)`).
- The task id on its own line (`RB-12.1`); older commits cite Linear keys (`NOL-123`).
- Never a `Co-Authored-By` or other AI attribution line, in a commit or a PR description.
- One logical step per commit; a schema change carries its migration folder.

## 7. Sync with other workers (ENG-537, ENG-560)

A worker runs in one of two modes, and the brief from `pnpm task prompt` says which: **solo**
(the branch syncs to `master` itself) or **coordinated plan** (the branch is merged into a plan
branch by the coordinator). Never mix them on one branch.

### Solo: sync to `master`

Before a ticket: `git fetch origin && git rebase origin/master`. When the ticket's gates pass, `scripts/worker-sync.sh` rebases your branch on `origin/master` and
pushes it to `master`, retrying if another worker pushed first (`SYNC_REMOTE` and `SYNC_BRANCH`
override the remote and the branch). After the rebase it runs `pnpm task check --ids`: if another
worker claimed the same plan number, run the `pnpm task renumber <folder>` it prints (the later
timestamp moves), commit, and sync again. It also stops when two migration folders share a timestamp
(`pnpm check:migrations`: rename yours, ENG-550) or when `pnpm-lock.yaml` no longer matches the
`package.json` files (`pnpm check:lockfile`: run `pnpm install` and commit, ENG-551). On a
conflict keep both sides' intent; for `pnpm-lock.yaml` take either side, run `pnpm install` and
commit the result, then rerun the script.
Stay inside the files your ticket owns; changes to shared wiring (`feature-modules.ts`,
`packages/core`, root config) stay minimal and additive.

### Coordinated plan: merge into the plan branch

A plan run with `task-coordinate` (ENG-539) lives on `plan/bp-12`; each phase has a branch
`task/bp-12-1` from it, in its own worktree.

- The phase worker commits on its branch and stops there: no push, no `scripts/worker-sync.sh`,
  nothing on `master`.
- To take newer work from the plan (a conflict, a phase it builds on):
  `git merge plan/bp-12`, or `git merge origin/plan/bp-12` when the plan branch is pushed. Never
  `git rebase`: it replays the plan's `--no-ff` merges into the phase branch as flat commits
  (hundreds of files in one diff), which the coordinator's next merge brings in twice.
- The coordinator merges each phase branch with `git merge --no-ff`, and brings `master` in with
  `git merge origin/master`, never a rebase. `scripts/worker-sync.sh` refuses a `plan/*` branch
  for the same reason. The plan ends in one pull request to `master`.

## Dependencies (ENG-534, ENG-535)

- Change a version by name and exact version only:
  `pnpm --filter <pkg> add <name>@<version>`, or edit the `package.json` and run `pnpm install`.
- Never `pnpm dedupe`, `pnpm up -r`, or `pnpm update` without package names.
- A major bump starts from the package's migration guide. If it is blocked (peer range, unreleased
  version, native rebuild), leave the old version and say why.
- `react`, `react-dom`, `@types/react`, `@types/react-dom`: one version, in `pnpm-workspace.yaml`
  `overrides`. Bump them there, never in an app's `package.json`.
- A dependency with an install script runs it only if it is listed in `onlyBuiltDependencies`
  (same file).
- A native dependency in `apps/mobile` means the dev client must be rebuilt
  (`pnpm --filter mobile ios`); say so in your report.
- `apps/web` lists only packages it uses (`pnpm check:deps`, ENG-262); mobile's unused
  dependencies fail `pnpm --filter mobile lint:unused` (ENG-393).

## Docs (ENG-536)

- Rules live in the spec; docs explain the map and cite rule IDs. When a rule, a command or a
  folder changes, the docs that name it change in the same commit.
- A doc names only commands that exist in a `package.json` or under `scripts/`.
- A link that cites code by line, `[text](` + `../<path>:<line>)`, must resolve: `pnpm check:docs`.
- Entry points for agents: the root `CLAUDE.md` (every session), `apps/rust-api/CLAUDE.md`,
  `apps/web/CLAUDE.md`, `apps/mobile/CLAUDE.md` (when working in that app), `AGENTS.md` (other
  agents). Keep them short; they point here and to the architecture docs.

## Known traps

| Trap | What happened | Rule |
|---|---|---|
| `pnpm dedupe` across the workspace | `react` 19.3.0 and `react-dom` 19.3.1 split; `@repo/email` stopped rendering and OTP mail failed silently | ENG-534 |
| Two copies of `vue` | vue-i18n augmented the wrong copy and every `$t` failed typecheck; bump `vue` in `apps/web/package.json` + `pnpm install` | ENG-535 |
| `apps/specs` on another Vite major than Nuxt | `nuxt.config.ts` fails on the Tailwind plugin type | ENG-535 |
| Vite 8 `manualChunks` | a chunk group pulled the Vue runtime in, so every page loaded AG Grid; the web config has none | [web](web-architecture.md#lessons) |
| `nuxt build` and `nuxt typecheck` in parallel | both write `.nuxt/` and break each other | [web](web-architecture.md#lessons) |
| `$fetch` imported from `.nuxt/fetch` | it is a Nuxt global; import nothing | [web](web-architecture.md#imports) |
| Stale `@repo/core` / `@repo/email` `dist`, `openapi.yaml`, Orval output or exported mail templates after a pull | unrelated type errors everywhere, or an API that refuses to boot for missing mail templates; `pnpm generate` | ENG-530, ENG-545, ENG-601 |
| `nuxt dev` reachable only on `::1` | an IPv4-only browser cannot open it; `pnpm --filter web dev --host 127.0.0.1` | [web](web-architecture.md#lessons) |
| A route file moved on mobile | deep links and push `url`s break | ENG-108 |
