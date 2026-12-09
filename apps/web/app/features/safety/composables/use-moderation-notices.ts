import { useEventListener } from '@vueuse/core';
import {
  acknowledgeModerationNotice,
  myModerationNotices,
} from '~/core/api/__generated__/member/moderation/moderation';
import type { Notice } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { computed, onMounted, ref } from 'vue';

/**
 * MOD-36..38: the member's unacknowledged moderator warnings, checked on
 * mount and whenever the tab regains focus; `current` is the one to show.
 */
export function useModerationNotices() {
  const notices = ref<Notice[]>([]);
  const fetching = ref(false);
  const acknowledging = ref(false);

  async function load() {
    if (fetching.value) return;
    fetching.value = true;
    try {
      notices.value = (await myModerationNotices()).notices ?? [];
    } catch {
      // A failed check keeps what is shown; the next focus retries.
    } finally {
      fetching.value = false;
    }
  }

  onMounted(load);
  useEventListener(window, 'focus', () => void load());

  const current = computed(() => notices.value[0] ?? null);

  /** "I understand" on `current`; it leaves the queue once the API has it. */
  async function acknowledge(): Promise<ApiFailure | null> {
    const notice = current.value;
    if (!notice || acknowledging.value) return null;
    acknowledging.value = true;
    try {
      await acknowledgeModerationNotice(notice.id);
      notices.value = notices.value.filter((n) => n.id !== notice.id);
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      acknowledging.value = false;
    }
  }

  return { current, acknowledging, acknowledge };
}
