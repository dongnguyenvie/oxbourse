# Boilerplate

A Rust + TypeScript boilerplate (API, web, admin, mobile) with auth, realtime, files, notifications, admin console and demo modules (chats, photos, safety, moderation, store subscriptions).

This file says **what the boilerplate gives a new project** and **how we work**. Detailed business
logic lives in the spec (see [Spec](#spec)); tasks live in the repo (`apps/specs/specs/tasks/`,
`pnpm task`). It sits at the root of the monorepo; paths below are relative to it.

| | |
|---|---|
| Spec | `apps/specs/specs/boilerplate/` (browse with `pnpm --filter @repo/specs dev` → http://127.0.0.1:3002) |
| API | `apps/rust-api/` — Rust REST (axum + utoipa, OpenAPI 3.1) + sqlx + Postgres |
| Web | `apps/web/` — Nuxt + shadcn-vue + Tailwind: the web app (home, members, chat, photos, profile), public legal pages, admin console |
| Mobile | `apps/mobile/` — Expo + Expo Router + NativeWind + React Native Reusables |
| References | `mockups/boilerplate-redesign.html` (visual reference only, not a spec) |

## Product

### In one sentence

A starting point for a member-based app: sign up, sign in, keep a profile and a photo gallery,
message other members, block and report them, and run the whole thing from an admin console.

### Core loop

```
Sign up → Onboarding (name) → Home → Members → Open chat → Message
      → (Block / Report when needed) → Admin console reviews reports and appeals
```

The loop is a **demo**: each step exists so a fork can see a module working end to end, then keep,
change or delete it.

## Features

- 🟢 **Foundation** — in every fork; the project builds on it.
- 🧪 **Demo module** — a working sample of a kept module; a fork keeps, adapts or removes it.

### 1. Sign-in & sign-up (foundation)

| Feature | Kind |
|---|---|
| Sign in with email + OTP | 🟢 Foundation |
| Sign in with phone number + OTP (Twilio, stub or email sandbox) | 🟢 Foundation ([accounts › Phone sign-in](apps/specs/specs/boilerplate/accounts.md#phone-sign-in)) |
| Sign in with Google, Apple and Facebook | 🟢 Foundation |
| Accept Terms of Service and Privacy Policy at sign-up (consent recorded) | 🟢 Foundation |
| Onboarding: name, then the account is active | 🟢 Foundation |
| Sessions on several devices, sign out, sign out everywhere | 🟢 Foundation |
| Change email / recover account via a linked Google or Apple identity | 🟢 Foundation |
| Delete account in-app (required by the App Store) | 🟢 Foundation |
| Download my personal data | 🟢 Foundation ([accounts › Data export](apps/specs/specs/boilerplate/accounts.md#data-export)) |

### 2. Members, files and photos

| Feature | Kind |
|---|---|
| Member directory: active members except me and the ones I blocked | 🧪 Demo (entry point of chat, block and report) |
| Private and public file uploads through the files module | 🟢 Foundation |
| Photo gallery: upload (HEIC → JPEG, metadata stripped), list, delete, reorder, see another member's gallery | 🧪 Demo (photos) |

### 3. Chat

| Feature | Kind |
|---|---|
| Open or return the 1-1 conversation with a member (a `ConversationGate` decides who may; default: not blocked either way) | 🧪 Demo (chats) |
| Realtime text and photo messages, unsend | 🧪 Demo (chats) |
| Read receipts, typing indicator, unread counts | 🧪 Demo (chats) |
| Conversation list sorted by latest message | 🧪 Demo (chats) |

### 4. Safety & moderation

| Feature | Kind |
|---|---|
| Block a member | 🧪 Demo (safety) |
| Report a member with a reason, from a profile or a chat, with the messages attached as evidence | 🧪 Demo (safety) |
| Warn, suspend, ban and restore; ban list; appeals | 🧪 Demo (moderation) |
| Rate limits on sends and sign-in attempts | 🟢 Foundation |

### 5. Notifications

| Feature | Kind |
|---|---|
| Push (Expo) and email for events a module raises; tapping a push opens the screen (deep link) | 🟢 Foundation |
| Turn each notification type on or off | 🟢 Foundation |

### 6. Store subscriptions

| Feature | Kind |
|---|---|
| App Store / Google Play receipt verification and store notifications | 🧪 Demo (subscriptions) |
| Entitlements, with one generic `PREMIUM` entitlement; mobile paywall screen | 🧪 Demo (subscriptions) |

### 7. App & settings

| Feature | Kind |
|---|---|
| English and Vietnamese UI, default English (i18n built in from the start) | 🟢 Foundation |
| Terms of Service, Privacy Policy and Community Guidelines pages in the app | 🟢 Foundation |
| Contact support / send feedback | 🟢 Foundation |
| Force update and maintenance mode (block outdated app versions) | 🟢 Foundation |

### 8. Admin & operations

| Feature | Kind |
|---|---|
| Admin console: members, roles and permissions, audit log of every staff action | 🟢 Foundation |
| Moderation queue: reports, appeals, ban list | 🧪 Demo (moderation) |
| App configuration, legal documents, support inbox, job queues | 🟢 Foundation |
| Metrics dashboard | 🟢 Foundation |

### 9. Engineering (not user-facing)

| Feature | Kind |
|---|---|
| Error tracking for app and API (Sentry) | 🟢 Foundation |
| Product analytics events behind one interface | 🟢 Foundation |
| Cache, pub/sub, queue (memory or Redis), events outbox, realtime hub | 🟢 Foundation |
| Generators (`pnpm gen`) for modules, operations, jobs, events, pages, screens | 🟢 Foundation |

### Decisions

1. **Demo modules stay** (chats, photos, safety, moderation, store subscriptions) as working
   samples; the foundation does not depend on them.
2. **All sign-in methods stay**: email OTP, phone OTP, Google, Apple, Facebook.
3. **Admin console** lives in `apps/web` next to the web app and the legal pages.
4. **Market**: English and Vietnamese from day one, English by default.
5. **Auth0 is dropped.** The API verifies Google / Apple id tokens itself and issues
   its own JWT sessions; admins use email + password + TOTP.
6. **One monorepo** for API, web, mobile and spec.

## Business-logic principles

1. **Block beats everything.** Blocked members never see each other again in the member
   directory or chat.
2. **Negative actions are never revealed.** Nobody learns they were blocked or reported.
3. **No conversation without the gate.** A conversation opens only when the
   `ConversationGate` allows the pair.
4. **The spec is the source of truth.** Behaviour the spec does not describe is written there
   first (ENG-531).
5. **Staff actions are audited.** Every warn, suspend, ban, restore and role change leaves an
   audit row.
6. **A member owns their data.** Delete and export are in the app, and every table with a member
   id is listed in `apps/rust-api/crates/modules/users/src/domain/registry.rs` (ENG-129).
7. **Real money goes through the app stores.** Subscriptions use in-app purchase;
   the server only verifies receipts and grants entitlements.

The spec expands each principle into concrete rules.

## Engineering

### API — Rust + REST

A pnpm + turbo monorepo. The API keeps domain-agnostic infrastructure (`crates/kernel` and `crates/infra`: cache,
queue, pub/sub, realtime hub, mail, push, uploads, tracing) and one
crate per domain module (`crates/modules/<name>`). It serves REST under `/v1` with an OpenAPI 3.1
contract and one WebSocket for realtime events; both clients generate their service layer from the
contract. The spec lists every module and what it owns
([Spec index](apps/specs/specs/boilerplate/_index.md)); the code map is
[`docs/rust-api-architecture.md`](docs/rust-api-architecture.md).

### Web — Nuxt + shadcn-vue

- The app in the browser: home, members, chat, photo gallery, profile. No in-app purchase on the web.
- Public pages: landing, Terms, Privacy, Community Guidelines, support.
- Admin console under `/admin`.

### Mobile — Expo + NativeWind

- Latest Expo SDK, Expo Router (tabs: Home, Chat, Profile).
- NativeWind for Tailwind plus React Native Reusables (shadcn-style components).
- REST to the API through a service layer generated from its OpenAPI contract, and one
  WebSocket for realtime events.

## How we work

1. **Spec first.** A feature has a spec in `apps/specs/specs/boilerplate/` before
   it is built. If the spec is wrong, fix the spec, then the code.
2. **Tasks in the repo.** A plan folder under `apps/specs/specs/tasks/` with a phase file per
   ticket; `pnpm task` drives them (`docs/workflow.md`).
3. **Workers.** Several agents on several machines, coordinated with Orca orchestration,
   sync through one shared git remote (see `CLAUDE.md`). Feature tickets carry no tests, no build,
   typecheck only; test tickets come after them.

## Spec

Lives in `apps/specs/specs/boilerplate/`, starting from `_index.md`.
