# Code standards

The code standards are the engineering rules in `apps/specs/specs/boilerplate/engineering.md`; this
page only says where each topic lives. Cite the rule ID in code and reviews, not this page.

| Topic | Section of engineering.md | Rules |
|---|---|---|
| Module layout, file names, import paths, components and drivers | *API module conventions*, *API structure* | ENG-350..356, ENG-470..481, ENG-569..571 |
| REST operation, payload and page names, the contract file | *REST contract and pagination* | ENG-58..66, ENG-572, ENG-573 |
| Guards and principals | *API guards* | ENG-67..72 |
| Error codes and `apperror` (problem+json) | *API errors* | ENG-51..57 |
| Env vars and secrets | *API configuration* | ENG-73..78 |
| Rate limits | *API rate limits* | ENG-81..83 |
| Time zones, time helpers, events, queues and schedules, enums | *API runtime conventions*, *API structure* | ENG-89..91, ENG-102..104, ENG-483..488, ENG-574 |
| Tables, columns, enum columns | *Database schema* | ENG-120..130 |
| Migrations and seed | *Migrations and seed* | ENG-400..405 |
| Go tests and HTTP tests | *API tests* | ENG-440..457, ENG-565, ENG-566 |
| Shared limits and enums on clients | *Shared contracts (web)* | ENG-240..242, ENG-320 |
| Client error handling | *Client errors (web and mobile)*, *Web errors* | ENG-95..101, ENG-360..368, ENG-300..307 |
| Web structure, stores, data access | *Web structure*, *Web data access* | ENG-380..386, ENG-410..412, ENG-458..463, ENG-430..433 |
| Web i18n, shell, tokens, UI states | *Web i18n*, *Web app shell*, *Web design tokens*, *Web UI states and formatting* | ENG-84..88, ENG-260..263, ENG-140..146 |
| Mobile structure, UI kit, routes, i18n | *Mobile structure*, *Mobile UI kit and routes*, *Mobile i18n* | ENG-370..393, ENG-490..498, ENG-105..114, ENG-340..345, ENG-150..154 |
| Generators | *Generators* | ENG-510..517 |
| Toolchain, gates, commits, dependencies, docs | *Workflow* | ENG-530..537 |

## Enums in short

The enum rules are the ones agents most often get wrong, so here is the path through them:

- A column with a closed set of values is `text`, and its Rust field is the enum of its one
  value set: in `crates/kernel/core/src/enums.rs` when a client or several modules use it (mirrored
  from `packages/core`), else in the owning module's `domain` (ENG-104, ENG-127, ENG-402).
- An enum a client needs lives in `packages/core/src/enums` (`pnpm gen core:enum`, which also
  appends the Rust mirror to `apps/rust-api/crates/kernel/core/src/enums.rs` with the same strings);
  `pnpm --filter rust-api check:enums` fails when a core enum has no mirror, when the value sets
  differ, or when `enums.rs` holds an enum core lacks (ENG-104, ENG-320, ENG-596).
- On web and mobile, an enum the API exposes is imported from `@repo/core` when core has it and its
  string values are the generated ones; an enum only the API knows stays the generated type
  (ENG-241, ENG-230). `ErrorCode`, `PermissionKey` and limits are always core's.
- Clients compare enum values through members, never string literals (ENG-320).
