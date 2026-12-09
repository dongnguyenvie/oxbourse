# @repo/core

Enums, constants and small pure helpers shared by `apps/web`, `apps/mobile` and
`packages/email`; the Rust API (`apps/rust-api`) mirrors the enums and error codes it uses in
`crates/kernel/core` (`enums.rs`, `codes.rs`) with the same strings (`pnpm --filter rust-api
check:enums`, ENG-574). One vocabulary, one place: a value stored in the database or sent
over the REST API is defined here once.

> Compiled package: `tsc` writes `dist/`, which is what the apps import. Run
> `pnpm --filter @repo/core build` after a change (`pnpm typecheck:all` does it first).

```bash
pnpm --filter @repo/core build   # src/ → dist/
pnpm --filter @repo/core dev     # watch mode
```

## Usage

```ts
import { ErrorCode, SubscriptionTier, TIER_ENTITLEMENTS, dayjs } from '@repo/core';
// dayjs comes pre-configured with its plugins (utc, timezone, …)
```

## Structure

```
packages/core/src/
├── constants/   # one file per domain: auth, chat, member, photo, rbac,
│                # safety, subscription, support, error-code, analytics-event…
├── enums/       # one file per domain: member, photo, chat, moderation,
│                # safety, subscription, permission, role-name… Every export is an enum
│                # (or a subset const object); the API mirrors the ones it uses in Go (ENG-104,
│                # ENG-574)
├── lib/         # dayjs (utc, timezone, …), time, text-rules and sms-sandbox helpers
└── index.ts     # barrel export, plus `CoreEnums` = the whole enums/ barrel
```

## Rules

- **No framework code**: no Vue, React or Node built-ins. It runs in the
  browser, React Native and the email renderer.
- **No side effects**, except `lib/dayjs.ts`, which extends its plugins on import.
- Every error code lives in `ErrorCode` (`constants/error-code.constant.ts`, ENG-52).
- Business rules that are numbers (quotas, limits, durations) are named constants here,
  referenced by the spec rule that defines them.
