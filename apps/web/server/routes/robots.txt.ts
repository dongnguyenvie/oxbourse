import { defineEventHandler, setHeader } from 'h3';
import { useRuntimeConfig } from '#imports';

/**
 * Served from a route rather than a static file so each deployment answers
 * for itself: a preview environment closes itself to crawlers via
 * NUXT_PUBLIC_SITE_ENV instead of inheriting production's rules.
 */
export default defineEventHandler((event) => {
  const config = useRuntimeConfig();
  const isProduction = (config.public.siteEnv as string) === 'production';

  setHeader(event, 'content-type', 'text/plain; charset=utf-8');
  setHeader(event, 'cache-control', 'public, max-age=3600');

  // Anything that is not production is closed to crawlers outright: a staging
  // copy competing with the real site for the same queries is worse than not
  // being indexed at all.
  if (!isProduction) {
    return 'User-agent: *\nDisallow: /\n';
  }

  const origin = String(config.public.siteUrl ?? '').replace(/\/+$/, '');

  return [
    'User-agent: *',
    'Allow: /',
    // Only the public pages are worth indexing.
    'Disallow: /app',
    'Disallow: /admin',
    'Disallow: /sign-in',
    'Disallow: /maintenance',
    '',
    ...(origin ? [`Sitemap: ${origin}/sitemap.xml`, ''] : []),
  ].join('\n');
});
