import { ROUTES } from '~/core/navigation/routes';

/** Every indexable public page, unprefixed — the sitemap reads this. */
export const PUBLIC_PATHS: readonly string[] = [
  ROUTES.public.home,
  ROUTES.public.terms,
  ROUTES.public.privacy,
  ROUTES.public.communityGuidelines,
  ROUTES.public.support,
];

/** `/terms` → `/vi/terms` for Vietnamese, unchanged for English. */
export function localizedPath(path: string, code: string): string {
  if (code !== 'vi') return path;
  return path === '/' ? '/vi' : `/vi${path}`;
}

/** `/vi/terms` → `/terms`, `/vi` → `/`. */
export function unprefixedPath(path: string): string {
  const stripped = path.replace(/^\/vi(?=\/|$)/, '');
  return stripped === '' ? '/' : stripped;
}
