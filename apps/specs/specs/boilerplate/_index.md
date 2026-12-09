---
title: Boilerplate
description: Product, glossary, the seven business-logic principles as numbered rules, shared constants, and the API module map.
order: 10
---

# Boilerplate

## Product

Boilerplate is a generic Rust + TypeScript starter: a REST API, a web app, an admin console and a
mobile app that share one contract. It ships the foundation every product needs — sign-in (email
and phone OTP, Google, Apple, Facebook), users and sessions, an admin console, file uploads,
app configuration, support, realtime events and notifications — plus five slim **demo modules**
kept as working samples for a fork: **chats** (text and photo messages between two members),
**photos** (a member's gallery), **safety** (block and report), **moderation** (ban list, warn /
suspend / ban, appeals) and **subscriptions** (App Store and Google Play plumbing with one generic
`PREMIUM` entitlement). A **member** signs in, gives a name, lists other members, opens a chat,
and can block or report another member at any time. Real money goes only through the app stores;
the repo has no payment-processor code.

Scope, phases and product decisions: `SUMMARY.md` at the repo root. This spec only
describes **MVP** behaviour unless a rule says "post-MVP".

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
- **Single source for tiers and numbers.** Tier names and quotas are defined once
  (SUB-2, `TIER_QUOTAS`); other rules cite SUB-2 or an entitlement. Shared numbers
  are core exports (see [Shared constants](#shared-constants)).

## Glossary

| Term | Meaning |
|---|---|
| **Member** | A user account of the app (not an admin). States: `onboarding`, `active`, `suspended`, `banned`, `deleted`. |
| **Admin** | A staff account (moderator or admin role) that signs in to the admin console with email + password + TOTP. Admins are not members. |
| **Conversation** | A 1-1 chat thread between two members, opened through the conversation gate (default: allowed unless either member blocked the other). |
| **Block** | One member hiding another permanently, in both directions. |
| **Report** | A member flagging another member to moderators, with a reason. Also blocks. |
| **Entitlement** | A capability the server grants after a verified store receipt; the boilerplate has one generic `PREMIUM` entitlement. |
| **Rolling window** | A period measured back from "now", not reset at midnight (e.g. "last 12 h"). |

## Principles

The principles from `SUMMARY.md`, each expanded into rules every module must obey. Numbers are
stable; a principle the strip cut stays as a withdrawn stub (see *Spec conventions*).

### P1 — 18+ is a hard rule

- **P1.1** (withdrawn: the boilerplate collects no date of birth; a fork that needs an age gate adds its own rule)

### P2 — Block beats everything

- **P2.1** A block is symmetric in effect: if A blocked B **or** B blocked A, the
  pair is "blocked".
- **P2.2** A blocked pair never appears in each other's member directory or
  conversation list, and cannot open each other's profile or gallery (API returns
  `NOT_FOUND`, never `FORBIDDEN`).
- **P2.3** (withdrawn: there is no pairing to end; blocking closes the pair's conversation to new messages through the conversation gate)
- **P2.4** (withdrawn)
- **P2.5** Every read path that returns another member (directory, conversations,
  profile or gallery by id, notifications) applies the block filter in the database
  query, not after pagination.
- **P2.6** A block cannot be undone by the member.
- **P2.7** A block survives either account's deletion within the 30-day purge window.

### P3 — Negative actions are never revealed

- **P3.1** No API, push, email or UI tells a member they were blocked or reported.
- **P3.2** After a block, the other member's client simply stops seeing the
  conversation and member on next fetch; no realtime event carries a reason.
- **P3.3** (withdrawn)
- **P3.4** Errors on paths touching another member use `NOT_FOUND` regardless of
  why (blocked, deleted, banned).
- **P3.5** Report outcomes (warned, suspended, banned) are never shown to the
  reporter or to anyone other than the subject and admins.

### P4 — A conversation needs the gate

- **P4.1** A conversation is opened only through the `ConversationGate` port
  (`CanMessage(ctx, from, to)`), has exactly two members and is returned, not
  duplicated, when it already exists.
- **P4.2** Sending a message requires membership of the conversation and an open
  gate; otherwise the API returns `NOT_FOUND`.
- **P4.3** Block, ban or deletion of either member makes the conversation
  unreadable for both. Messages are kept for 180 days for moderation evidence,
  then purged.
- **P4.4** There is no message request and no message before a conversation exists.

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

### P7 — Real money goes through the app stores

- **P7.1** The paid entitlement is sold only as an App Store / Google Play
  auto-renewable subscription. The web app
  sells nothing and shows "manage on your phone".
- **P7.2** The server grants an entitlement only after verifying a receipt /
  purchase token with Apple or Google, and updates it from store server
  notifications (renewal, expiry, refund, revoke).
- **P7.3** Clients never decide entitlement; every paid feature
  is enforced by the API.
- **P7.4** Entitlement ends at the store's expiry time; refunds and revocations
  remove it within 5 minutes of the store notification.
- **P7.5** One purchase is bound to one member account; a receipt already bound
  to another account is rejected with `RECEIPT_IN_USE`.

## Shared constants

Each value is exported once from `packages/core` (`@repo/core`, files
`src/constants/<domain>.constant.ts`, ENG-130); API, web and mobile import it instead of re-declaring the
number. Admin-tunable values live in app config; the number here is the default.
When a value changes, change the core export and this table in the same commit.

| Value | Default | Core export | Rule |
|---|---|---|---|
| Photos per member | 2–9 (BP-1.9 may trim) | `PHOTO_LIMITS` | — |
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
| `infra/*` crates | Cache, pub/sub, queue, rate limiter, token provider, hasher, crypto, upload provider (S3), mailer (OTP and account mail), SMS, push, audit log writer, realtime hub, image processing, observability; each a trait with its drivers (ENG-587) | [Engineering](/specs/boilerplate/engineering#api-structure) | `mail` |
| `kernel/*` crates, `bins/*`, `app` | Error contract, cursor pagination, clock, ids, validation (`kernel/core`); HTTP helpers and middlewares (auth, permissions, rate limit); config, `Deps`, wiring and the module list, enums mirrored from core | [Engineering](/specs/boilerplate/engineering#rest-contract-and-pagination) | `housekeeping` (sweeps registered by each module) |
| `auth` | Email and SMS OTP, Google / Apple / Facebook id-token sign-in, identities, sessions, member auth | [Accounts](/specs/boilerplate/accounts) | — |
| `users` | User row, status, name onboarding, consent, delete / restore / purge, data export, last active, member directory | [Accounts](/specs/boilerplate/accounts) | `users` |
| `photos` | Member gallery: upload, list, delete, reorder (uses `files`) | [Accounts](/specs/boilerplate/accounts) | — |
| `files` | Presign → upload → confirm → claim, 24 h cleanup | [Chat](/specs/boilerplate/chat) | — |
| `chats` | Conversations (through the conversation gate), text and photo messages, unsend, read receipts, typing, unread summary, retention | [Chat](/specs/boilerplate/chat) | `chats` |
| `realtime` | The member WebSocket `/v1/realtime`: auth, per-member delivery of realtime events over `pubsub` | [Engineering](/specs/boilerplate/engineering#realtime-websocket), [Chat](/specs/boilerplate/chat) | — |
| `safety` | Block, report with snapshots, user flags, message rate limits | [Safety](/specs/boilerplate/safety) | — |
| `moderation` | Ban list, report and flag queues and claims, sanctions (warn, suspend, ban, restore), member notices, appeals | [Moderation](/specs/boilerplate/moderation) | `moderation` |
| `notifications` | Push tokens, push sending and receipts, per-type preferences, deep links, marketing email (`src/app/` campaign use cases) | [Notifications](/specs/boilerplate/notifications) | `notifications`, `marketing` |
| `subscriptions` | Store receipt verification, store notifications, one generic `PREMIUM` entitlement | [Subscriptions](/specs/boilerplate/subscriptions) | — |
| `appconfig` | Min app version, maintenance mode, tunable limits | [App settings](/specs/boilerplate/app-settings) | — |
| `support` | Contact support / feedback, screenshot upload | [App settings](/specs/boilerplate/app-settings#support) | `support` |
| `admin` | Admin console API: admin auth (password + TOTP), accounts and roles, user search and detail, audit log, metrics dashboard | [Admin](/specs/boilerplate/admin) | `metrics` |

A module not in this table does not exist: code outside the Boilerplate spec is
not added to the API.
