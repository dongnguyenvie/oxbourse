import { defineNuxtPlugin, useCookie, useNuxtApp, useRequestURL } from '#imports';
import { LOCALE_COOKIE } from '~/shared/utils/constants';

/**
 * Re-applies the language saved by the switcher (see useLocalePreference).
 * Uses `$i18n` rather than the composable: useI18n() needs a component setup.
 */
export default defineNuxtPlugin(async () => {
  // Public pages take their language from the URL (/ is EN, /vi/ is VI), so
  // a saved choice must not rewrite them; it applies to the unprefixed areas.
  const { pathname } = useRequestURL();
  if (!/^\/(app|admin|sign-in|maintenance)(\/|$)/.test(pathname)) return;

  const i18n = useNuxtApp().$i18n;
  const saved = useCookie<string | null>(LOCALE_COOKIE).value;
  const match = i18n.locales.value.find((l) => l.code === saved);
  if (match && match.code !== i18n.locale.value) await i18n.setLocale(match.code);
});
