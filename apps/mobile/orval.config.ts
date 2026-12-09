import { defineConfig } from 'orval';

// Member operations only (the staff `admin-*` tags belong to the web admin console). The contract is
// `apps/rust-api/openapi.yaml` (`pnpm --filter rust-api openapi`); the output is gitignored and made by
// `pnpm --filter mobile api:generate`.
const MEMBER_TAGS = [
  'auth',
  'users',
  'photos',
  'chats',
  'realtime',
  'safety',
  'moderation',
  'subscriptions',
  'notifications',
  'support',
  'appconfig',
];

export default defineConfig({
  api: {
    input: { target: '../rust-api/openapi.yaml', filters: { tags: MEMBER_TAGS } },
    output: {
      mode: 'tags-split',
      target: './src/core/api/__generated__',
      schemas: './src/core/api/__generated__/models',
      client: 'react-query',
      httpClient: 'fetch',
      clean: true,
      namingConvention: 'kebab-case',
      override: {
        mutator: { path: './src/core/api/client.ts', name: 'apiFetch' },
        // The service returns the body; `apiFetch` throws an ApiRequestError on a non-2xx response.
        fetch: { includeHttpResponseReturnType: false },
        enumGenerationType: 'union',
      },
    },
    hooks: { afterAllFilesWrite: 'node scripts/dedupe-models.mjs' },
  },
});
