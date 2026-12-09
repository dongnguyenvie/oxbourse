import { updateLocale } from '~/core/api/__generated__/member/users/users';
import { UpdateLocaleRequestLocale } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/** APP-3 / WEB-12a: the account's language (`updateLocale`), which sets the language of emails and of the app on other devices. */
export function useAccountLocale() {
  async function saveLocale(code: string): Promise<ApiFailure | null> {
    try {
      await updateLocale({
        locale: code === 'vi' ? UpdateLocaleRequestLocale.vi : UpdateLocaleRequestLocale.en,
      });
      return null;
    } catch (e) {
      return errorFailure(e);
    }
  }

  return { saveLocale };
}
