import { useCookie, useI18n } from '#imports';
import { LOCALE_COOKIE } from '~/shared/utils/constants';

const ONE_YEAR_S = 60 * 60 * 24 * 365;

/**
 * The member's language choice on this device. Browser detection is off
 * (APP-2), so the choice is kept in a cookie: the language switcher writes it,
 * plugins/locale-preference.client.ts reads it back on load. Once the profile
 * carries `locale` (APP-3), the signed-in value takes over.
 */
export function useLocalePreference() {
  const { locale, locales, setLocale } = useI18n();
  const cookie = useCookie<string | null>(LOCALE_COOKIE, { maxAge: ONE_YEAR_S, sameSite: 'lax' });

  type LocaleCode = typeof locale.value;

  function isSupported(code: string | null | undefined): code is LocaleCode {
    return !!code && locales.value.some((l) => l.code === code);
  }

  async function choose(code: string) {
    if (!isSupported(code)) return;
    cookie.value = code;
    await setLocale(code);
  }

  return { locale, locales, choose };
}
