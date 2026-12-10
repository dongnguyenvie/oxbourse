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
  UpdateMyCopyWalletRequest,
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
  const sharesLoadMoreError = ref<ApiFailure | null>(null);
  const mirrorsFailure = ref<ApiFailure | null>(null);
  const mirrorsLoadMoreError = ref<ApiFailure | null>(null);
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

  /** `null` on success (ENG-302); a failure keeps the rows and stays in `sharesLoadMoreError`. */
  async function moreShares(): Promise<ApiFailure | null> {
    if (!sharesMore.value) return null;
    sharesLoadMoreError.value = null;
    try {
      const page = await listMyCopyProfitShares({
        first: PAGE_SIZE,
        role: 'copier',
        after: sharesMore.value,
      });
      shares.value = [...shares.value, ...(page.data ?? [])];
      sharesMore.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
    } catch (e) {
      sharesLoadMoreError.value = errorFailure(e);
    }
    return sharesLoadMoreError.value;
  }

  /** The mirrored copies of one portfolio, or its next page with `more`; `null` clears the list. */
  async function showMirrors(portfolioId: string | null, more = false): Promise<ApiFailure | null> {
    mirrorsFailure.value = null;
    mirrorsLoadMoreError.value = null;
    if (!more) {
      mirrorsFor.value = portfolioId;
      mirrors.value = [];
      mirrorsMore.value = null;
    }
    if (!portfolioId) return null;
    try {
      const page = await listMyCopyMirrors({
        first: PAGE_SIZE,
        portfolioId,
        ...(more && mirrorsMore.value ? { after: mirrorsMore.value } : {}),
      });
      if (mirrorsFor.value !== portfolioId) return null;
      mirrors.value = [...(more ? mirrors.value : []), ...(page.data ?? [])];
      mirrorsMore.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
      return null;
    } catch (e) {
      const failed = errorFailure(e);
      if (mirrorsFor.value === portfolioId) (more ? mirrorsLoadMoreError : mirrorsFailure).value = failed;
      return failed;
    }
  }

  /** Runs one write and reloads on success; `null` on success (ENG-302). */
  async function act(run: () => Promise<unknown>): Promise<ApiFailure | null> {
    try {
      await run();
    } catch (e) {
      return errorFailure(e);
    }
    await refresh();
    return null;
  }

  const update = (portfolioId: string, body: UpdateMyCopyWalletRequest) =>
    act(() => updateMyCopyWallet(portfolioId, body));
  const unfollow = (portfolioId: string, closePositions: boolean) =>
    act(() => unfollowLeadTrader(portfolioId, { closePositions }));

  return {
    wallets,
    shares,
    mirrors,
    mirrorsFor,
    mirrorsHasMore: () => !!mirrorsMore.value,
    sharesHasMore: () => !!sharesMore.value,
    sharesLoadMoreError,
    mirrorsFailure,
    mirrorsLoadMoreError,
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
