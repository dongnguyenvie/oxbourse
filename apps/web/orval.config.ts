import { defineConfig } from 'orval';

/**
 * Service layer for the Rust API, generated from `apps/rust-api/openapi.yaml`
 * (`pnpm --filter rust-api openapi`). Two outputs: the member app (member tags) and
 * the admin console (`admin-*` tags). Features call only the generated tag modules.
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
  'copytrading',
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
  'admin-copytrading',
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

function output(target: string, tags: string[], mutator: string) {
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
        mutator: {
          path: mutator === 'client' ? './app/core/api/client.ts' : './app/features/admin/admin-fetch.ts',
          name: mutator === 'client' ? 'apiFetch' : 'adminFetch',
        },
        fetch: { includeHttpResponseReturnType: false },
      },
    },
  };
}

export default defineConfig({
  member: output('member', MEMBER_TAGS, 'client'),
  admin: output('admin', ADMIN_TAGS, 'admin-fetch'),
});
