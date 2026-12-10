import { formatMinor, toDisplay } from '@repo/core';
import { storeToRefs } from 'pinia';
import { onMounted, ref, computed } from 'vue';
import { createTransfer, listBalances } from '~/core/api/__generated__/member/ledger/ledger';
import { listAssets } from '~/core/api/__generated__/member/assets/assets';
import { claimPaperFunds, paperAccount } from '~/core/api/__generated__/member/paper/paper';
import type {
  CreateTransferRequestFrom,
  CreateTransferRequestTo,
  PaperAccountResponse,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useBinaryStore } from '../binary-store';
import { QUOTE_SCALE, type BinaryBook } from '../binary-types';

const BOOK_KEY = 'oxb.binary.book';

/**
 * XUI-3, PAP-3, PAP-7: the active book (explicit switch, remembered in this browser, `paper`
 * until the member picks real money), the USDT balances of its `binary` and `funding` wallets,
 * and the paper faucet. Amounts are minor-unit digit strings, formatted through `bigint`.
 */
export function useBinaryAccount() {
  const { book } = storeToRefs(useBinaryStore());
  const assetId = ref<string | null>(null);
  const binaryMinor = ref(0n);
  const fundingMinor = ref(0n);
  const paper = ref<PaperAccountResponse | null>(null);
  const loaded = ref(false);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);

  const scale = computed(() => paper.value?.scale ?? QUOTE_SCALE);
  const binaryDisplay = computed(() => toDisplay(binaryMinor.value, scale.value));
  const fundingDisplay = computed(() => toDisplay(fundingMinor.value, scale.value));

  async function refreshBalances() {
    try {
      if (!assetId.value) {
        const usdt = (await listAssets()).assets.find((a) => a.code === 'USDT' && a.enabled);
        assetId.value = usdt?.id ?? null;
      }
      let binary = 0n;
      let funding = 0n;
      let after: string | undefined;
      for (;;) {
        const page = await listBalances({ first: 100, after, book: book.value });
        for (const row of page.data ?? []) {
          if (row.assetId !== assetId.value) continue;
          if (row.walletType === 'binary') binary = BigInt(row.available);
          if (row.walletType === 'funding') funding = BigInt(row.available);
        }
        if (!page.pageInfo.hasNextPage || !page.pageInfo.endCursor) break;
        after = page.pageInfo.endCursor;
      }
      binaryMinor.value = binary;
      fundingMinor.value = funding;
      if (book.value === 'paper') paper.value = await paperAccount();
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    } finally {
      loaded.value = true;
    }
  }

  /** The member's explicit choice; never switched by the app (PAP-3). */
  async function setBook(next: BinaryBook) {
    if (next === book.value) return;
    book.value = next;
    try {
      localStorage.setItem(BOOK_KEY, next);
    } catch {
      // Storage blocked: the choice lasts for this page view only.
    }
    loaded.value = false;
    await refreshBalances();
  }

  /** Claims the faucet (PAP-5), which credits the paper `funding` wallet, then moves it to `binary`. */
  async function claim(): Promise<boolean> {
    busy.value = true;
    failure.value = null;
    try {
      paper.value = await claimPaperFunds();
      await refreshBalances();
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      busy.value = false;
    }
  }

  /** Moves the whole `funding` balance of the active book to the `binary` wallet (LED-30, PAP-7). */
  async function moveFundingToBinary(): Promise<boolean> {
    if (!assetId.value || fundingMinor.value <= 0n) return false;
    busy.value = true;
    failure.value = null;
    try {
      await createTransfer(
        {
          assetId: assetId.value,
          amount: formatMinor(fundingMinor.value),
          from: 'funding' as CreateTransferRequestFrom,
          to: 'binary' as CreateTransferRequestTo,
          book: book.value,
        },
        { headers: { 'Idempotency-Key': crypto.randomUUID() } },
      );
      await refreshBalances();
      return true;
    } catch (e) {
      failure.value = errorFailure(e);
      return false;
    } finally {
      busy.value = false;
    }
  }

  onMounted(() => {
    try {
      const stored = localStorage.getItem(BOOK_KEY);
      if (stored === 'real' || stored === 'paper') book.value = stored;
    } catch {
      // Storage blocked: keep the default.
    }
    void refreshBalances();
  });

  return {
    book,
    paper,
    binaryMinor,
    binaryDisplay,
    fundingMinor,
    fundingDisplay,
    scale,
    loaded,
    busy,
    failure,
    refresh: refreshBalances,
    setBook,
    claim,
    moveFundingToBinary,
  };
}
