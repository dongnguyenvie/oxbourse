import { localizedPath, unprefixedPath } from '../public-paths';
import { useHead, useI18n, useRoute, useRuntimeConfig } from '#imports';

interface PublicSeoInput {
  /** Already translated, without the brand suffix. */
  title: string;
  description: string;
  /** Private pages (maintenance) ask crawlers to stay away. */
  noindex?: boolean;
}

/**
 * Title, description, canonical, `hreflang` EN/VI and Open Graph for a public
 * page. Canonical and alternates are absolute (NUXT_PUBLIC_SITE_URL); without
 * it the tags stay relative so a dev server still renders.
 */
export function usePublicSeo(input: () => PublicSeoInput) {
  const { t, locale, locales } = useI18n();
  const config = useRuntimeConfig();
  const route = useRoute();
  const origin = String(config.public.siteUrl ?? '').replace(/\/+$/, '');

  useHead(() => {
    const seo = input();
    const base = unprefixedPath(route.path);
    const brand = t('brand.name');
    // The home page leads with the brand; every other page keeps the app.vue
    // template (ENG-260). Open Graph gets the full title.
    const home = base === '/';
    const title = home ? `${brand} · ${seo.title}` : `${seo.title} · ${brand}`;
    const absolute = (code: string) => `${origin}${localizedPath(base, code)}`;
    const ogLocale = (code: string) => (code === 'vi' ? 'vi_VN' : 'en_US');
    const image = `${origin}/og-image.png`;

    return {
      title: seo.title,
      ...(home ? { titleTemplate: `${brand} · %s` } : {}),
      htmlAttrs: { lang: locale.value },
      meta: [
        { name: 'description', content: seo.description },
        { name: 'robots', content: seo.noindex ? 'noindex, nofollow' : 'index, follow' },
        { property: 'og:type', content: 'website' },
        { property: 'og:site_name', content: brand },
        { property: 'og:title', content: title },
        { property: 'og:description', content: seo.description },
        { property: 'og:url', content: absolute(locale.value) },
        { property: 'og:locale', content: ogLocale(locale.value) },
        ...locales.value
          .filter((l) => l.code !== locale.value)
          .map((l) => ({ property: 'og:locale:alternate', content: ogLocale(l.code) })),
        { property: 'og:image', content: image },
        { property: 'og:image:width', content: '1200' },
        { property: 'og:image:height', content: '630' },
        { name: 'twitter:card', content: 'summary_large_image' },
        { name: 'twitter:title', content: title },
        { name: 'twitter:description', content: seo.description },
        { name: 'twitter:image', content: image },
      ],
      link: seo.noindex
        ? []
        : [
            { rel: 'canonical', href: absolute(locale.value) },
            ...locales.value.map((l) => ({
              rel: 'alternate' as const,
              hreflang: l.code,
              href: absolute(l.code),
            })),
            { rel: 'alternate', hreflang: 'x-default', href: absolute('en') },
          ],
    };
  });
}
