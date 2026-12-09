import { unsubscribeMarketingEmail as unsubscribeRequest } from '~/core/api/__generated__/member/notifications/notifications';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/** MKT-15: the footer-link opt-out; the signed token is the proof. */
export async function unsubscribeMarketingEmail(token: string): Promise<ApiFailure | null> {
  try {
    await unsubscribeRequest({ token });
    return null;
  } catch (error) {
    return errorFailure(error);
  }
}
