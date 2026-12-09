import {
  notificationPreferences,
  updateNotificationPreferences,
} from '~/core/api/__generated__/member/notifications/notifications';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

export type NotificationPreferenceKey = 'newMessage';

/** NTF-13, NTF-26: per-type push toggles for the member's phones, saved at once and switched back if the save fails. */
export function useNotificationPreferences() {
  const preferences = ref<Record<NotificationPreferenceKey, boolean>>({
    newMessage: true,
  });
  const loaded = ref(false);
  const saving = ref<NotificationPreferenceKey | null>(null);

  async function refresh() {
    try {
      preferences.value = { ...(await notificationPreferences()).preferences };
      loaded.value = true;
    } catch {
      // Not loaded: the setting stays disabled.
      loaded.value = false;
    }
  }

  async function choose(key: NotificationPreferenceKey, value: boolean): Promise<ApiFailure | null> {
    const previous = preferences.value[key];
    preferences.value[key] = value;
    saving.value = key;
    try {
      preferences.value = { ...(await updateNotificationPreferences({ [key]: value })).preferences };
      return null;
    } catch (e) {
      preferences.value[key] = previous;
      return errorFailure(e);
    } finally {
      saving.value = null;
    }
  }

  return { preferences, loaded, saving, refresh, choose };
}
