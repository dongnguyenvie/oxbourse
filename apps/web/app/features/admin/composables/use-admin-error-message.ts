import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useAdminFormat } from './use-admin-format';

/** ENG-97 with `ns = 'admin'`; `ADMIN_LOCKED` names when the lock ends in admin date format, `CLAIMED` who holds the item. */
export function useAdminErrorMessage() {
  const message = useErrorMessage('admin');
  const { formatDateTime } = useAdminFormat();
  return (failure: ApiFailure | null): string | null => {
    if (!failure) return null;
    const until = typeof failure.extras.until === 'string' ? formatDateTime(failure.extras.until) : '';
    const claim = failure.extras.claim as { moderatorName?: string } | null | undefined;
    return message(failure, { until, name: claim?.moderatorName ?? '' });
  };
}
