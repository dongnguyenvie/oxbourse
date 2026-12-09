import { z } from 'zod';

/**
 * ENG-261: the schema of every runtimeConfig key (defaults in nuxt.config.ts,
 * overridden by `NUXT_PUBLIC_*` / `NUXT_*` env vars). Nuxt turns numeric and
 * boolean-looking env values into numbers and booleans, so ids and flags
 * accept both and come out as strings. An optional URL is `''` when unset.
 */
const text = z.union([z.string(), z.number()]).transform(String);
const optionalUrl = z.union([z.literal(''), z.url()]);

const publicConfigSchema = z.object({
  apiEndpoint: text.pipe(z.string().min(1, 'NUXT_PUBLIC_API_ENDPOINT is required')),
  useSsl: z.union([z.string(), z.boolean()]),
  siteUrl: optionalUrl,
  siteEnv: z.string().min(1),
  appStoreUrl: optionalUrl,
  playStoreUrl: optionalUrl,
  demoInboxUrl: optionalUrl,
  demoContactName: text,
  demoContactEmail: z.union([z.literal(''), z.email()]),
  demoSmsEmailDomain: text,
  googleClientId: text,
  facebookAppId: text,
  appleServicesId: text,
  appleRedirectUri: optionalUrl,
  sentryDsn: optionalUrl,
  sentryRelease: text,
  posthogKey: text,
  posthogHost: z.url(),
});

const runtimeConfigSchema = z.object({ public: publicConfigSchema });

/**
 * Parses the runtime config and throws one error listing every bad key. The
 * Nitro plugin `server/plugins/runtime-config.ts` runs it at server start, so
 * a misconfigured deployment never serves a page.
 */
export function assertRuntimeConfig(config: unknown) {
  const result = runtimeConfigSchema.safeParse(config);
  if (result.success) return result.data;
  const issues = result.error.issues
    .map((issue) => `  - ${issue.path.join('.')}: ${issue.message}`)
    .join('\n');
  throw new Error(`[runtime-config] invalid configuration:\n${issues}`);
}
