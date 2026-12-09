# Agent instructions

The instructions for every coding agent in this repo live in the `CLAUDE.md` files; this file only
points to them, so there is one copy to keep current (ENG-536).

1. Read [`CLAUDE.md`](CLAUDE.md) first: the apps, the rules that apply everywhere and the worker
   flow.
2. Before working in an app, read its file:
   [`apps/rust-api/CLAUDE.md`](apps/rust-api/CLAUDE.md),
   [`apps/web/CLAUDE.md`](apps/web/CLAUDE.md),
   [`apps/mobile/CLAUDE.md`](apps/mobile/CLAUDE.md).
3. Step by step (setup, spec, generators, gates, commit, dependencies, known traps):
   [`docs/workflow.md`](docs/workflow.md).
4. Where code goes and why: [`docs/rust-api-architecture.md`](docs/rust-api-architecture.md),
   [`docs/web-architecture.md`](docs/web-architecture.md),
   [`docs/mobile-architecture.md`](docs/mobile-architecture.md).
5. Tasks: `apps/specs/specs/tasks/` and `pnpm task` (ENG-538). The planning and ticket skills are
   in `packages/repo-skills/skills/` (`task-plan`, `task-run`, `task-coordinate`); `pnpm skills:link` links them into
   `.claude/skills` and `.agents/skills`.
6. The rules themselves, with IDs: `apps/specs/specs/boilerplate/engineering.md`; the business
   spec: `apps/specs/specs/boilerplate/_index.md`.
