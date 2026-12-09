import { ref } from 'vue';
import {
  listMyCopyMirrors,
  listMyCopyProfitShares,
  listMyCopyWallets,
  unfollowLeadTrader,
  updateMyCopyWallet,
} from '~/core/api/__generated__/member/copytrading/copytrading';
import type {
  CopyMirrorView,
  CopyProfitShareView,
  CopyWalletView,
  UpdateMyCopyWalletInputBody,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

const PAGE_SIZE = 20;

/**
 * XUI-20: the member's copy wallets (CPY-15), the profit shares paid (CPY-45), the mirrored
 * copies of one wallet (CPY-44), the controls update and the unfollow.
 */
export function useMyCopies() {
  const wallets = ref<CopyWalletView[]>([]);
  const shares = ref<CopyProfitShareView[]>([]);
  const mirrors = ref<CopyMirrorView[]>([]);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const sharesMore = ref<string | null>(null);
  const mirrorsMore = ref<string | null>(null);
  const mirrorsFor = ref<string | null>(null);
  let walletRun = 0;

  async function refresh() {
    const mine = ++walletRun;
    try {
      const [w, s] = await Promise.all([
        listMyCopyWallets({ first: 100 }),
        listMyCopyProfitShares({ first: PAGE_SIZE, role: 'copier' }),
      ]);
      if (mine !== walletRun) return;
      wallets.value = w.data ?? [];
      shares.value = s.data ?? [];
      sharesMore.value = s.pageInfo.hasNextPage ? (s.pageInfo.endCursor ?? null) : null;
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      if (mine !== walletRun) return;
      failure.value = errorFailure(e);
    }
  }

  async function moreShares() {
    if (!sharesMore.value) return;
    const page = await listMyCopyProfitShares({ first: PAGE_SIZE, role: 'copier', after: sharesMore.value });
    shares.value = [...shares.value, ...(page.data ?? [])];
    sharesMore.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
  }

  /** The mirrored copies of one portfolio; `null` clears the list. */
  async function showMirrors(portfolioId: string | null, more = false) {
    if (!portfolioId) {
      mirrorsFor.value = null;
      mirrors.value = [];
      mirrorsMore.value = null;
      return;
    }
    const page = await listMyCopyMirrors({
      first: PAGE_SIZE,
      portfolioId,
      ...(more && mirrorsMore.value ? { after: mirrorsMore.value } : {}),
    });
    mirrorsFor.value = portfolioId;
    mirrors.value = [...(more ? mirrors.value : []), ...(page.data ?? [])];
    mirrorsMore.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
  }

  async function update(portfolioId: string, body: UpdateMyCopyWalletInputBody) {
    await updateMyCopyWallet(portfolioId, body);
    await refresh();
  }

  async function unfollow(portfolioId: string, closePositions: boolean) {
    await unfollowLeadTrader(portfolioId, { closePositions });
    await refresh();
  }

  return {
    wallets,
    shares,
    mirrors,
    mirrorsFor,
    mirrorsHasMore: () => !!mirrorsMore.value,
    sharesHasMore: () => !!sharesMore.value,
    loaded,
    failure,
    refresh,
    moreShares,
    showMirrors,
    update,
    unfollow,
  };
}

export type MyCopiesState = ReturnType<typeof useMyCopies>;
