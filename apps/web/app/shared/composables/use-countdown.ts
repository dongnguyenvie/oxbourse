import { useIntervalFn, useNow } from '@vueuse/core';
import { computed } from 'vue';
import { formatDuration } from '~/shared/utils/format-duration';

/**
 * ENG-144: a live label for a future ISO timestamp (a code's resend, a quota
 * reset, a suspension's end): `m:ss`, `h:mm:ss` from one hour.
 *
 * `getTarget` is read on every tick rather than passed as a ref so the target
 * can change out from under it (e.g. the reset time arriving from the API
 * after mount) without the caller having to re-wire anything. Remaining time
 * is a computed over (target, now): a target that resolves after setup reads
 * as live the moment it lands.
 *
 * `running` while the target is in the future; `expired` once a target has
 * passed (not while there is none), so a caller can refetch on it.
 */
export function useCountdown(getTarget: () => string | null | undefined) {
  const now = useNow({ scheduler: (cb) => useIntervalFn(cb, 1000) });

  const remainingMs = computed(() => {
    const target = getTarget();
    return target ? new Date(target).getTime() - now.value.getTime() : 0;
  });

  const running = computed(() => remainingMs.value > 0);
  const expired = computed(() => !!getTarget() && remainingMs.value <= 0);
  const label = computed(() => formatDuration(remainingMs.value, { round: 'up' }));

  return { label, running, expired };
}
