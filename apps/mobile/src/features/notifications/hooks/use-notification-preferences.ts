import { useState } from 'react';
import {
  updateNotificationPreferences,
  useNotificationPreferences as useNotificationPreferencesQuery,
} from '@/core/api/__generated__/notifications/notifications';
import { attempt, ok, readApiError, type Result } from '@/core/api';
import type { PreferenceKey, Preferences } from '../types';

/** NTF-13: per-type toggles, stored on the member; all on until changed. */
export function useNotificationPreferences() {
  const query = useNotificationPreferencesQuery();
  const [local, setLocal] = useState<Partial<Preferences>>({});
  const server = query.data?.preferences;
  const preferences: Preferences = {
    newMessage: local.newMessage ?? server?.newMessage ?? true,
  };

  // Optimistic: the switch moves at once and goes back if the API refuses.
  async function toggle(key: PreferenceKey, value: boolean): Promise<Result> {
    setLocal((prev) => ({ ...prev, [key]: value }));
    const result = await attempt(() => updateNotificationPreferences({ [key]: value }));
    setLocal((prev) => {
      const next = { ...prev };
      delete next[key];
      return next;
    });
    if (result.ok) void query.refetch();
    return result.ok ? ok() : result;
  }

  return {
    preferences,
    loading: query.isPending,
    error: !query.data && query.error ? readApiError(query.error) : null,
    toggle,
    reload: () => query.refetch(),
  };
}
