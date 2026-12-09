---
title: Oxbourse
description: Product, glossary, the seven business-logic principles as numbered rules, shared constants, and the API module map.
order: 10
---

# Oxbourse

## Product

Oxbourse is an open-source (Apache-2.0), self-hostable crypto exchange in Rust + TypeScript:
binary options (Up/Down rounds, MVP), a spot order book and USDT-M perpetual futures on one
double-entry ledger, with on-chain deposits and withdrawals on EVM Sepolia only, paper trading and
a market-maker bot. Behaviour and API shapes follow mainstream exchange conventions. It is for
education and self-hosting, not a custodial service. Start with [Exchange](/specs/oxbourse/exchange).

The foundation rules (accounts, admin, notifications, web, engineering) come from the
boilerplate this repo started from. Its demo modules and the mobile app were removed by plan OXB-1; their rule IDs stay as withdrawn
stubs. The only client app is `apps/web`.

Scope, phases and product decisions: `SUMMARY.md` at the repo root.

## Spec map

<!-- spec-map -->

The spec hub builds this table from the `prefixes` and `covers` front-matter of every spec file
in this folder (ENG-541); read raw, `pnpm lint:spec` prints the prefix of each file. Every prefix
that has rule definitions is declared by exactly one file, and `pnpm lint:spec` reads the prefixes
from there only (ENG-92).

Where a rule in a later spec seems to disagree with a principle below, the principle wins
and the spec is the one to fix.

## Spec conventions

- **A new spec file or prefix** carries its own spec-map row in its front-matter, next to
  `title`, `description` and `order`: `prefixes: [NTF, MKT]` (a one-line list of two to four
  capitals; one file per prefix; never the task prefix) and `covers: '…'`. Nothing in this file
  is edited, so parallel spec phases do not conflict here (ENG-541).
- **Stable IDs.** Rule IDs (`P2.3`, `ACC-13`, …) are stable: never renumber or
  reuse one. Tickets and code comments cite rule IDs.
- **Removed or moved rules** keep their row as a stub:
  `| ACC-110 | (withdrawn → ACC-125) |` (or `(withdrawn)` with no successor). A stub
  is permanent: `pnpm lint:spec` fails when an ID that was ever a stub (git history)
  gets rule text again or loses its row (ENG-540).
- **One definition format.** A rule is a table row whose first cell is the ID:
  `| DIS-30 | … |` under a `| Rule | Value |` (or `| ID | Rule |`) header. Field
  tables that need a rule cite a rule row instead of carrying the ID in a later
  column.
- **Numbering.** Older files reserve a block of 10 per section (`ACC-30..39`
  sessions, `ACC-120..` mobile auth screens); others number straight through. A new
  rule takes the next free number in its section's block, or opens a new block
  after the highest ID in the file. A suffix letter (`WEB-12f`) is allowed only for
  an insert that must sit next to an existing rule, in alphabetical order after it.
- **Parallel workers.** Two branches can pick the same next free number. Run
  `pnpm lint:spec` before `scripts/worker-sync.sh`; on a duplicate, the earlier rule
  keeps the ID and the later one takes the next free number (code citations move
  with it).
- **Phase markers.** A file whose rules are MVP says `Phase: 🟢 MVP.` in its intro;
  every post-MVP `##` section opens with exactly `Phase: 🔵 Post-MVP (HF-n).` (the
  task that specced it, ENG-538; sections specced earlier cite their Linear key, `NOL-n`), plus any
  scope note after it. A section without a marker
  has the file's phase. `SUMMARY.md` feature rows link the spec section and are
  updated in the same commit that ships the feature.
- **Formatting.** Spec files are formatted by hand: Prettier skips `*.md` (it splits
  table cells), so `pnpm format:check` says nothing about the spec. The spec's gate
  is `pnpm lint:spec` (ENG-92, ENG-532).
- **Single source for numbers.** A shared number is defined once as a core export and other
  rules cite it. Shared numbers are core exports (see [Shared constants](#shared-constants)).

## Glossary

| Term | Meaning |
|---|---|
| **Member** | A trader: a user account of the app (not an admin). States: `onboarding`, `active`, `suspended`, `banned`, `deleted`. |
| **Admin** | A staff account (admin role or a narrower staff role) that signs in to the admin console with email + password + TOTP. Admins are not members. |
| **Rolling window** | A period measured back from "now", not reset at midnight (e.g. "last 12 h"). |

## Principles

The principles from `SUMMARY.md`, each expanded into rules every module must obey. Numbers are
stable; a principle the strip cut stays as a withdrawn stub (see *Spec conventions*), and a new
principle takes the next free number.

### P1 — (withdrawn)

- **P1.1** (withdrawn)

### P2 — (withdrawn)

- **P2.1** (withdrawn)
- **P2.2** (withdrawn)
- **P2.3** (withdrawn)
- **P2.4** (withdrawn)
- **P2.5** (withdrawn)
- **P2.6** (withdrawn)
- **P2.7** (withdrawn)

### P3 — Another account is never revealed

- **P3.1** (withdrawn)
- **P3.2** (withdrawn)
- **P3.3** (withdrawn)
- **P3.4** Errors on paths touching another account use `NOT_FOUND` regardless of why
  (missing, deleted, not visible to the caller).
- **P3.5** (withdrawn)

### P4 — (withdrawn)

- **P4.1** (withdrawn)
- **P4.2** (withdrawn)
- **P4.3** (withdrawn)
- **P4.4** (withdrawn)

### P5 — (withdrawn)

- **P5.1** (withdrawn)
- **P5.2** (withdrawn)
- **P5.3** (withdrawn)
- **P5.4** (withdrawn)
- **P5.5** (withdrawn)

### P6 — (withdrawn)

- **P6.1** (withdrawn)
- **P6.2** (withdrawn)
- **P6.3** (withdrawn)
- **P6.4** (withdrawn)

### P7 — (withdrawn)

- **P7.1** (withdrawn)
- **P7.2** (withdrawn)
- **P7.3** (withdrawn)
- **P7.4** (withdrawn)
- **P7.5** (withdrawn)

### P8 — One ledger, nothing outside it

- **P8.1** Every balance change is a balanced double-entry posting on the ledger; no module
  keeps a money balance of its own ([Ledger](/specs/oxbourse/ledger)).
- **P8.2** Amounts are integers in an asset's minor units and rounding is explicit and against
  the member (EXC-10, EXC-11); clients parse JSON amounts as decimal strings (EXC-12).

### P9 — Engines are deterministic and replayable

- **P9.1** The same commands from the same snapshot give byte-identical events; state is rebuilt
  from the event log (EXC-21, EXC-22).

### P10 — Staff actions are audited

- **P10.1** Every staff action (role change, member status change, config change, manual ledger
  or risk action) writes an audit row with actor, target and reason; the audit log is
  append-only ([Admin](/specs/oxbourse/admin), [Exchange admin](/specs/oxbourse/trading-admin)).

### P11 — A member owns their data

- **P11.1** Delete and export are in the app (ACC-60, ACC-140..145), and every table with a
  member id is listed in `apps/rust-api/crates/modules/users/src/domain/registry.rs` (ENG-129).
  The ledger is the exception that stays: it is anonymised, never edited.

### P12 — Testnet only, no custody

- **P12.1** On-chain money is EVM Sepolia only; real keys never enter the repo and the signer
  sits behind a trait (EXC-94, [Security](/specs/oxbourse/security)). The product is for
  education and self-hosting, not a custodial service, and takes no app-store money.

## Shared constants

Each value is exported once from `packages/core` (`@repo/core`, files
`src/constants/<domain>.constant.ts`, ENG-130); API, web and mobile import it instead of re-declaring the
number. Admin-tunable values live in app config; the number here is the default.
When a value changes, change the core export and this table in the same commit.

| Value | Default | Core export | Rule |
|---|---|---|---|
| OTP code length (email and SMS) | 6 digits | `OTP.codeLength` | ACC-3 |
| OTP lifetime | 10 min | `OTP.ttlMinutes` | ACC-4 |
| OTP wrong attempts | 5 | `OTP.maxAttempts` | ACC-6 |
| OTP resend cooldown | 60 s | `OTP.resendCooldownSeconds` | ACC-7 |
| OTP requests | 10 per email per 24 h, 30 per IP per h | `OTP.perEmailPerDay`, `OTP.perIpPerHour` | ACC-9 |
| Access token TTL | 15 min | API config (`internal/config`) | ACC-30 |
| Refresh token TTL | 30 days (sliding) | API config (`internal/config`) | ACC-31 |
| Account purge after deletion | 30 days | API `DELETION_GRACE_DAYS` | ACC-61 |

## API module map

Every domain module under `apps/rust-api/crates/modules/`, with what it owns, its spec and the queue lane that carries
its background work (ENG-588): the module declares its lane's jobs and handlers and keeps
the logic they call. Infrastructure outside the modules is listed first (ENG-581). Spec files are named by feature and modules by noun, so
one spec can cover several modules.

| Module | Owns | Spec | Queue |
|---|---|---|---|
| `infra/*` crates | Cache, pub/sub, queue, rate limiter, token provider, hasher, crypto, upload provider (S3), mailer (OTP and account mail), SMS, push, audit log writer, realtime hub, observability; each a trait with its drivers (ENG-587) | [Engineering](/specs/oxbourse/engineering#api-structure) | `mail` |
| `kernel/*` crates, `bins/*`, `app` | Error contract, cursor pagination, clock, ids, validation (`kernel/core`); HTTP helpers and middlewares (auth, permissions, rate limit); config, `Deps`, wiring and the module list, enums mirrored from core | [Engineering](/specs/oxbourse/engineering#rest-contract-and-pagination) | `housekeeping` (sweeps registered by each module) |
| `auth` | Email OTP and Google id-token sign-in, identities, sessions, member auth | [Accounts](/specs/oxbourse/accounts) | — |
| `users` | User row, status, name onboarding, consent, delete / restore / purge, data export, last active | [Accounts](/specs/oxbourse/accounts) | `users` |
| `files` | Presign → upload → confirm → claim, 24 h cleanup | [Engineering](/specs/oxbourse/engineering) | — |
| `realtime` | The member WebSocket `/v1/realtime`: auth, per-member delivery of realtime events over `pubsub` | [Engineering](/specs/oxbourse/engineering#realtime-websocket) | — |
| `notifications` | Push tokens, push sending and receipts, per-type preferences, deep links, marketing email (`src/app/` campaign use cases) | [Notifications](/specs/oxbourse/notifications) | `notifications`, `marketing` |
| `appconfig` | Min app version, maintenance mode, tunable limits | [App settings](/specs/oxbourse/app-settings) | — |
| `support` | Contact support / feedback, screenshot upload | [App settings](/specs/oxbourse/app-settings#support) | `support` |
| `admin` | Admin console API: admin auth (password + TOTP), accounts and roles, user search and detail, audit log, metrics dashboard | [Admin](/specs/oxbourse/admin) | `metrics` |

The exchange modules (ledger, wallet, market data, binary, spot, futures, copy trading, paper
trading) are added by their own plans, each with a row here and its spec in
[Exchange](/specs/oxbourse/exchange).

A module not in this table does not exist: code outside the spec is not added to the API.
