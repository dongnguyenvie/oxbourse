import { defineConfig } from 'orval';

/**
 * Service layer for the Rust API, generated from `apps/rust-api/openapi.yaml`
 * (`pnpm --filter rust-api openapi`). Three outputs: the member app (member tags), the admin
 * console (`admin-*` tags) and the Nuxt session server routes (`server`, ENG-431). Features call only the generated tag modules.
 */
const MEMBER_TAGS = [
  'auth',
  'users',
  'realtime',
  'notifications',
  'support',
  'appconfig',
  'assets',
  'ledger',
  'wallet',
  'faucet',
  'marketdata',
  'futures',
  'spot',
  'binary',
  'paper',
];
const ADMIN_TAGS = [
  'admin-accounts',
  'admin-appconfig',
  'admin-assets',
  'admin-audit',
  'admin-auth',
  'admin-futures',
  'admin-faucet',
  'admin-ledger',
  'admin-binary',
  'admin-metrics',
  'admin-spot',
  'admin-support',
  'admin-users',
  'admin-wallet',
];

const INPUT = '../rust-api/openapi.yaml';

/** Spec fixes Orval needs. */
function fixSpec(spec: any) {
  // `legalDocument?locale=` and `LegalDocument.locale` share one enum name, which Orval emits twice.
  for (const methods of Object.values<any>(spec.paths ?? {})) {
    for (const op of Object.values<any>(methods)) {
      if (op?.operationId !== 'legalDocument') continue;
      for (const param of op.parameters ?? []) {
        if (param.name === 'locale' && param.schema?.enum) param.schema = { type: 'string' };
      }
    }
  }
  return spec;
}

/** Tags the Nuxt session server routes call (ENG-431): sign-in, refresh, restore and the admin session steps. */
const SERVER_TAGS = ['auth', 'users', 'admin-auth'];

const MUTATORS = {
  client: { path: './app/core/api/client.ts', name: 'apiFetch' },
  'admin-fetch': { path: './app/features/admin/admin-fetch.ts', name: 'adminFetch' },
  'server-fetch': { path: './app/core/api/server-fetch.ts', name: 'serverFetch' },
};

function output(target: string, tags: string[], mutator: keyof typeof MUTATORS) {
  return {
    input: { target: INPUT, filters: { tags }, override: { transformer: fixSpec } },
    output: {
      mode: 'tags-split' as const,
      target: `app/core/api/__generated__/${target}/services.ts`,
      schemas: `app/core/api/__generated__/${target}/models`,
      client: 'vue-query' as const,
      httpClient: 'fetch' as const,
      clean: true,
      override: {
        mutator: MUTATORS[mutator],
        fetch: { includeHttpResponseReturnType: false },
      },
    },
  };
}

export default defineConfig({
  member: output('member', MEMBER_TAGS, 'client'),
  admin: output('admin', ADMIN_TAGS, 'admin-fetch'),
  server: output('server', SERVER_TAGS, 'server-fetch'),
});
