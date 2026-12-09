import { resolveApiUrls } from '../api-url';
import { useRuntimeConfig } from '#imports';

/**
 * API URLs from runtime config (NUXT_PUBLIC_API_ENDPOINT, NUXT_PUBLIC_USE_SSL).
 */
export function useApiConfig() {
  const config = useRuntimeConfig();
  return resolveApiUrls(config.public.apiEndpoint, config.public.useSsl);
}
