import { defineEventHandler, setHeader } from 'h3';
import { PUBLIC_PATHS, localizedPath } from '~/features/marketing/public-paths';
import { useRuntimeConfig } from '#imports';

/**
 * Sitemap of the public pages, each listed once per language with `hreflang`
 * alternates. Locations are absolute from NUXT_PUBLIC_SITE_URL.
 */
export default defineEventHandler((event) => {
  const origin = String(useRuntimeConfig(event).public.siteUrl ?? '').replace(/\/+$/, '');
  const codes = ['en', 'vi'] as const;
  const loc = (path: string, code: string) => `${origin}${localizedPath(path, code)}`;

  const urls = PUBLIC_PATHS.flatMap((path) =>
    codes.map((code) =>
      [
        '  <url>',
        `    <loc>${loc(path, code)}</loc>`,
        ...codes.map((alt) => `    <xhtml:link rel="alternate" hreflang="${alt}" href="${loc(path, alt)}"/>`),
        `    <xhtml:link rel="alternate" hreflang="x-default" href="${loc(path, 'en')}"/>`,
        '  </url>',
      ].join('\n'),
    ),
  );

  setHeader(event, 'content-type', 'application/xml; charset=utf-8');
  setHeader(event, 'cache-control', 'public, max-age=3600');
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">',
    ...urls,
    '</urlset>',
    '',
  ].join('\n');
});
