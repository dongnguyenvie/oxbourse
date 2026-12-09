import { updateLocale } from '~/core/api/__generated__/member/users/users';
import { UpdateLocaleInputLocale } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/** APP-3 / WEB-12a: the account's language (`updateLocale`), which sets the language of emails and of the app on other devices. */
export function useAccountLocale() {
  async function saveLocale(code: string): Promise<ApiFailure | null> {
    try {
      await updateLocale({ locale: code === 'vi' ? UpdateLocaleInputLocale.vi : UpdateLocaleInputLocale.en });
      return null;
    } catch (e) {
      return errorFailure(e);
    }
  }

  return { saveLocale };
}
