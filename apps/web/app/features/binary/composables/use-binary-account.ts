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
import { openingBook } from '../binary-book';
import { useBinaryStore } from '../binary-store';
import { QUOTE_SCALE, type BinaryBook } from '../binary-types';

const BOOK_KEY = 'oxb.binary.book';

function storedBook(): string | null {
  try {
    return localStorage.getItem(BOOK_KEY);
  } catch {
    return null; // Storage blocked: as if the member never chose.
  }
}

/**
 * XUI-3, XUI-13, PAP-3, PAP-7: the active book (explicit switch, remembered in this browser;
 * before the first choice, the book the member has money in), the USDT balances of its `binary`
 * and `funding` wallets, and the paper faucet. Amounts are minor-unit digit strings, formatted through `bigint`.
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
  /** False until the opening book is decided: the screen names no mode before that. */
  const opened = ref(false);

  const scale = computed(() => paper.value?.scale ?? QUOTE_SCALE);
  const binaryDisplay = computed(() => toDisplay(binaryMinor.value, scale.value));
  const fundingDisplay = computed(() => toDisplay(fundingMinor.value, scale.value));

  async function readWallets(of: BinaryBook) {
    if (!assetId.value) {
      const usdt = (await listAssets()).assets.find((a) => a.code === 'USDT' && a.enabled);
      assetId.value = usdt?.id ?? null;
    }
    let binary = 0n;
    let funding = 0n;
    let after: string | undefined;
    for (;;) {
      const page = await listBalances({ first: 100, after, book: of });
      for (const row of page.data ?? []) {
        if (row.assetId !== assetId.value) continue;
        if (row.walletType === 'binary') binary = BigInt(row.available);
        if (row.walletType === 'funding') funding = BigInt(row.available);
      }
      if (!page.pageInfo.hasNextPage || !page.pageInfo.endCursor) break;
      after = page.pageInfo.endCursor;
    }
    return { binary, funding };
  }

  async function refreshBalances() {
    try {
      const wallets = await readWallets(book.value);
      binaryMinor.value = wallets.binary;
      fundingMinor.value = wallets.funding;
      if (book.value === 'paper') paper.value = await paperAccount();
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    } finally {
      loaded.value = true;
    }
  }

  /** XUI-13: picks the book once on opening. */
  async function openBook() {
    const stored = storedBook();
    if (stored) {
      book.value = openingBook(stored, 0n);
      return;
    }
    try {
      const real = await readWallets('real');
      book.value = openingBook(null, real.binary + real.funding);
    } catch {
      // The balance read that follows reports the failure; the book stays as it is.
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

  onMounted(async () => {
    await openBook();
    opened.value = true;
    await refreshBalances();
  });

  return {
    book,
    opened,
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
