import { ErrorCode, type QueueItemType } from '@repo/core';
import {
  adminClaimQueueItem,
  adminReleaseQueueItem,
} from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type { Claim, ClaimInputBodyType } from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { type MaybeRefOrGetter, onBeforeUnmount, onMounted, ref, toValue, watch } from 'vue';
import { setInterval } from '#imports';

/** Re-claim well inside the 30-minute lock (MOD-12a) while the tab is visible; an idle tab lets it lapse. */
const REFRESH_MS = 10 * 60 * 1000;

/**
 * Holds the MOD-12 claim on the item that is open: claims on open, refreshes
 * while the tab is visible, releases on leave. `heldBy` is the other
 * moderator's claim when `CLAIMED` came back; deciding is then refused.
 */
export function useQueueClaim(type: QueueItemType, id: MaybeRefOrGetter<string | null>) {
  const claim = ref<Claim | null>(null);
  const heldBy = ref<Claim | null>(null);
  const failure = ref<ApiFailure | null>(null);
  let timer: ReturnType<typeof setInterval> | null = null;

  async function take() {
    const itemId = toValue(id);
    if (!itemId) return;
    const result = await adminCall(() =>
      adminClaimQueueItem({ type: type as ClaimInputBodyType, id: itemId }),
    );
    if (itemId !== toValue(id)) return;
    if (result.failure) {
      claim.value = null;
      heldBy.value =
        result.failure.code === ErrorCode.CLAIMED
          ? ((result.failure.extras.claim as Claim | null) ?? null)
          : null;
      failure.value = result.failure.code === ErrorCode.CLAIMED ? null : result.failure;
      return;
    }
    claim.value = result.data.claim;
    heldBy.value = null;
    failure.value = null;
  }

  function release(itemId: string | null) {
    if (!itemId || claim.value?.itemId !== itemId) return;
    claim.value = null;
    void adminCall(() => adminReleaseQueueItem({ type: type as ClaimInputBodyType, id: itemId }));
  }

  function onVisible() {
    if (document.visibilityState === 'visible') void take();
  }

  watch(
    () => toValue(id),
    (next, previous) => {
      release(previous ?? null);
      heldBy.value = null;
      void take();
    },
    { immediate: true },
  );

  onMounted(() => {
    timer = setInterval(() => {
      if (document.visibilityState === 'visible') void take();
    }, REFRESH_MS);
    document.addEventListener('visibilitychange', onVisible);
  });

  onBeforeUnmount(() => {
    if (timer) clearInterval(timer);
    document.removeEventListener('visibilitychange', onVisible);
    release(toValue(id));
  });

  /** A decision ends the claim on the server (MOD-12a); forget it so leaving does not release twice. */
  function forget() {
    claim.value = null;
  }

  return { claim, heldBy, failure, take, forget };
}
