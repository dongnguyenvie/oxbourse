/**
 * Term list for `pnpm check:strip` (scripts/check-strip.mjs, ENG-561): what a fork of this repo
 * must not keep once the boilerplate's demo is stripped (docs/new-project.md §6).
 *
 * ┌──────────────────────────────────────────────────────────────────────────────────────────┐
 * │ FORK: EDIT THIS FILE. It lists the Boilerplate itself (its names) and its demo modules    │
 * │ (chats, photos, safety, moderation, store subscriptions). In this repo the check fails by │
 * │ design: it lists what is here.                                                            │
 * │ - Drop a term or a prefix when the fork keeps that module (docs/new-project.md §2).       │
 * │ - A hit you reviewed and keep goes in ALLOW with a reason, never a deleted term.          │
 * └──────────────────────────────────────────────────────────────────────────────────────────┘
 *
 * A group:
 *   name      shown in the report and selected with `--group <name>`
 *   paths     git pathspecs to scan (tracked files); default: the whole repo
 *   exclude   globs skipped for this group, on top of EXCLUDE
 *   words     true: every pattern is matched as a word or a camelCase / snake_case part, ignoring
 *             case (`gallery` hits `GalleryGrid`, `getGallery`, `GALLERY_LIMIT`, not `Galleria`);
 *             false: the pattern is a plain JS regex source, case-sensitive unless it says `(?i:…)`
 *   advisory  true: hits are listed for review but do not fail the check
 *   patterns  JS regex sources; file paths are matched as well as file contents
 */

/** Never scanned: this list, the guide that names every term, lockfile, generated code. */
export const EXCLUDE = [
  'scripts/strip-terms.mjs',
  'docs/new-project.md',
  'pnpm-lock.yaml',
  '**/__generated__/**',
  'apps/rust-api/openapi.yaml',
  'apps/rust-api/crates/infra/mailer/templates/gen/**',
  // The strip plan that made this repo is named after the old product.
  'apps/specs/specs/tasks/**',
];

/** Reviewed hits that stay: { path: '<glob>', line: '<regex source, optional>', why: '<reason>' }. */
export const ALLOW = [
  {
    path: 'apps/rust-api/migrations/*_baseline.sql',
    why: 'an applied migration is never edited (ENG-400); the fork writes its own baseline (docs/new-project.md §3.7)',
  },
  {
    path: 'packages/repo-skills/IMPROVEMENTS.md',
    why: 'retrospective of past plans: it names the product those plans built (history, not code)',
  },
  // The demo modules' spec files are permanent stubs (ENG-540): a title and withdrawn rule IDs.
  ...['chat', 'photos', 'safety', 'moderation', 'subscriptions'].map((f) => ({
    path: `apps/specs/specs/oxbourse/${f}.md`,
    why: 'withdrawn spec file kept as stubs (ENG-540, ENG-562)',
  })),
  {
    path: 'apps/specs/specs/oxbourse/_index.md',
    line: 'demo modules|SUB-2|Photos',
    why: 'the withdrawn demo modules are named once, in the product paragraph and spec conventions',
  },
  {
    path: 'apps/specs/specs/oxbourse/engineering.md',
    why: 'foundation conventions that use the removed demo modules as examples (chats, photos, conversation); each example is reworded when its rule is next edited',
  },
  {
    path: 'apps/specs/specs/oxbourse/admin.md',
    line: 'ADM-25|ADM-47|^## |hidden|suspended',
    why: 'staff sanctions (suspend, ban, restore) are part of the exchange admin',
  },
  {
    path: 'apps/specs/specs/oxbourse/accounts.md',
    line: 'ACC-60|ACC-141|ACC-180|ACC-62|ACC-104|ACC-105',
    why: "account deletion and export rules name the removed modules' data only to say it is gone",
  },
  {
    path: 'apps/specs/specs/oxbourse/notifications.md',
    line: 'NTF-16|MKT-20',
    why: 'generic push and email-provider wording (a subscription to an SNS topic)',
  },
  {
    path: 'apps/specs/specs/oxbourse/web-shell.md',
    line: 'photo-overlay|WSH-43',
    why: 'a design token name and the design-system gallery',
  },
  ...['pubsub', 'realtime'].map((m) => ({
    path: `apps/rust-api/crates/infra/${m}/**`,
    why: 'the pub/sub `Subscription` and a socket subscription: infrastructure vocabulary, not the store subscriptions module',
  })),
  {
    path: 'apps/rust-api/crates/**',
    line: '[Pp]rofile[_ ]?[Pp]hoto|PROFILE_PHOTO',
    why: 'the member profile image is a kept file feature (FileFeatureType::PROFILE_PHOTO, ENG-70); the wire value stays',
  },
  {
    path: 'packages/core/src/enums/file-media.enum.ts',
    line: 'PROFILE_PHOTO',
    why: 'the member profile image file feature (mirrors the Rust enum)',
  },
  {
    path: 'mockups/boilerplate-redesign.html',
    line: 'images\\.unsplash\\.com/photo-',
    why: 'stock image URLs of the visual reference: `photo-<id>` is part of the Unsplash path',
  },
  // The notifications push pipeline is built around one NEW_MESSAGE type (conversation id, presence,
  // blocks) and keeps its consumer ports; OXB-1.3 binds them to the no-ops of adapters/noop.rs.
  ...[
    'apps/rust-api/crates/modules/notifications/**',
    'apps/rust-api/crates/modules/notifications_port/**',
    'apps/rust-api/crates/app/src/adapters/noop.rs',
    'apps/rust-api/crates/app/tests/files_support_notifications_flows.rs',
  ].map((path) => ({
    path,
    line: '(?i:conversation|photo|subscription)',
    why: 'push pipeline of the NEW_MESSAGE type and generic SNS subscription confirmation: replaced when the exchange adds its own notification types',
  })),
  // The exchange's own subscriptions, upstream price feeds and market streams, not the store
  // subscriptions module. Each entry names the rule that needs it and allows only that word.
  ...[
    [
      'apps/rust-api/crates/infra/feeds/**',
      '(?i:subscription)',
      'MKD-1: a feed adapter subscribes to an upstream trade stream; one wire format names the field so',
    ],
    [
      'apps/specs/specs/oxbourse/market-data.md',
      'channel:"trade",subscription,',
      'MKD-1: the wire format of a feed adapter',
    ],
    [
      'apps/specs/specs/oxbourse/market-data.md',
      '^\\| MKD-28 ',
      "MKD-28: a replica's subscription to a stream topic falls behind",
    ],
    [
      'apps/specs/specs/oxbourse/trading-web.md',
      '^\\| XUI-2 ',
      "XUI-2: a change of symbol or interval moves the chart's stream subscription",
    ],
    [
      'apps/rust-api/crates/modules/realtime/src/http/realtime.rs',
      "the socket's subscription",
      'MKD-28: the close code when the server lost the subscription of a socket',
    ],
    [
      'apps/web/app/core/api/realtime.ts',
      'Subscriptions are counted per stream',
      'MKD-20, XUI-8: stream subscriptions are sent again after a reconnect',
    ],
    [
      'apps/web/app/features/chart/composables/use-candle-feed.ts',
      'moves the stream subscription',
      'XUI-2: the candle stream subscription of the chart',
    ],
  ].map(([path, line, why]) => ({ path, line, why })),
  {
    path: 'docs/web-architecture.md',
    line: 'owns the subscription',
    why: 'generic event subscription',
  },
  {
    path: 'docs/design-guidelines.md',
    line: 'photo-overlay',
    why: 'design token name',
  },
  // Withdrawn sections keep their heading and a one-line note (ENG-562): the anchors stay valid.
  ...[
    ['apps/specs/specs/oxbourse/subscriptions.md', '^## Promo codes|^## Consumable packs'],
    ['apps/specs/specs/oxbourse/web.md', '^## Matches, likes you'],
  ].map(([path, line]) => ({ path, line, why: 'withdrawn section kept as a stub (ENG-562)' })),
];

export const GROUPS = [
  {
    name: 'names',
    // docs/new-project.md §6: the boilerplate's own names, which the rename of §3.3 replaces.
    words: false,
    patterns: [
      '(?i:go-ts-boilerplate)',
      '(?i:rust-ts-boilerplate)',
      'com\\.example\\.boilerplate',
      '(?<![A-Za-z0-9])BP-[0-9]+',
    ],
  },
  {
    name: 'prefixes',
    // Rule prefixes of the demo modules' spec files, cited in code: CHA (chat), PHO (photos),
    // SAF (safety), MOD (moderation), SUB (subscriptions). Drop the prefix of a module you keep.
    paths: ['apps', 'packages', 'scripts'],
    exclude: ['apps/specs/specs/**'],
    words: false,
    patterns: ['(?<![A-Za-z])(?:CHA|PHO|SAF|MOD|SUB)-[0-9]+'],
  },
  {
    name: 'terms',
    // The demo modules' vocabulary. Drop the lines of a module the fork keeps.
    words: true,
    patterns: [
      // chats
      'conversations?',
      'chat[ _-]?messages?',
      'send[ _-]?message',
      'message[ _-]?(?:added|removed|sent|input|list)',
      'typing[ _-]?indicators?',
      'read[ _-]?receipts?',
      'conversation[ _-]?gate',
      // photos
      'photos?',
      'gallery',
      'galleries',
      // safety
      'block[ _-]?(?:list|ed[ _-]?members?|member|user)s?',
      'blocked[ _-]?members?',
      'report[ _-]?(?:reasons?|sheet|member|snapshots?)',
      'underage',
      // moderation: `suspend`, `ban list` and `appeal` stay out of this list; the status table of
      // accounts and the exchange's staff actions use them (OXB-1.7).
      // subscriptions
      'subscriptions?',
      'entitlements?',
      'store[ _-]?(?:products?|transactions?|notifications?)',
      'paywall',
      'expo[ _-]?iap',
    ],
  },
  {
    name: 'review',
    // Generic words other products also use. Listed, not failed; a fork that is done reviews every
    // hit and moves the ones that stay to ALLOW.
    paths: ['apps', 'packages', 'scripts', 'docs'],
    words: true,
    advisory: true,
    patterns: ['demo', 'sandbox', 'directory', 'safety', 'chats?', 'reports?', 'blocks?'],
  },
];
