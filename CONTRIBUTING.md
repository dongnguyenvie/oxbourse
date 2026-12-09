# Contributing to Oxbourse

Thanks for helping. Oxbourse is spec-first: behaviour is written into the spec
(`apps/specs/specs/oxbourse/`) before or in the same commit as the code (ENG-531).

## Setup

Node 24.22 (`.nvmrc`), pnpm 10, Rust stable (`apps/rust-api/rust-toolchain.toml`), Docker or Podman.
Then `pnpm install && pnpm generate`; see `docs/workflow.md`.

## Before a commit

- Run the gates of each app you touched (`CLAUDE.md` rule 11) and `pnpm format:check`.
- Never commit credentials (SEC-1..4); the pre-commit hook runs gitleaks on staged files.
- Copy third-party code only from MIT, Apache-2.0 or BSD sources, with attribution in
  `THIRD_PARTY.md` (OSS-3).

## Commits and pull requests

- Commit messages: `<area>: <what>`, the task id on its own line (ENG-533, EXC-95).
- Sign off each commit (`git commit -s`, Developer Certificate of Origin).
- One topic per pull request; link the task (`OXB-n.m`) and the rule IDs it implements.

## Code of conduct

This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).
