import { Locale } from '@repo/core';
import { setLocale } from '@/core/i18n';
import { reportError } from '@/core/observability';
import { usePending } from '@/core/api';
import { updateLocale } from '@/core/api/__generated__/users/users';

/** APP-3, APP-4: switch at once and keep it on the device, then store it on the member (`updateLocale`). */
export function useChangeLanguage() {
  const { pending, track } = usePending();
  const changeLanguage = (locale: Locale) =>
    track(async () => {
      await setLocale(locale);
      // Best effort: the device choice already applies; the server copy only drives push and email language.
      await updateLocale({ locale: locale === Locale.VI ? 'vi' : 'en' }).catch((e) =>
        reportError(e, 'settings.locale'),
      );
    });
  return { changeLanguage, pending };
}
