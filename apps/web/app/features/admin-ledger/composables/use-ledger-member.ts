import {
  adminLedgerBalances,
  adminLedgerEntries,
} from '~/core/api/__generated__/admin/admin-ledger/admin-ledger';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { reactive, ref } from 'vue';
import type { AdminLedgerBalance, AdminLedgerBook, AdminLedgerEntry } from '../admin-ledger-types';

const BALANCES_PAGE = 100;
const ENTRIES_PAGE = 50;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** One member's balances and ledger postings (XAD-31, `exchange:ledger_read`), newest postings first. */
export function useLedgerMember(initialMemberId = '') {
  const filters = reactive<{ memberId: string; book: AdminLedgerBook }>({
    memberId: initialMemberId,
    book: 'real',
  });
  const balances = ref<AdminLedgerBalance[]>([]);
  const entries = ref<AdminLedgerEntry[]>([]);
  const loading = ref(false);
  const busy = ref(false);
  const searched = ref(false);
  const invalidMember = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function loadEntries() {
    busy.value = true;
    const result = await adminCall(() =>
      adminLedgerEntries({
        memberId: filters.memberId.trim(),
        book: filters.book,
        first: ENTRIES_PAGE,
        after: pages.after.value ?? undefined,
      }),
    );
    busy.value = false;
    failure.value = result.failure;
    if (result.failure) {
      entries.value = [];
      return;
    }
    entries.value = result.data.data ?? [];
    pages.received(result.data.pageInfo);
  }

  async function search() {
    const memberId = filters.memberId.trim();
    invalidMember.value = !UUID.test(memberId);
    if (invalidMember.value) return;
    loading.value = true;
    searched.value = true;
    pages.reset();
    const result = await adminCall(() =>
      adminLedgerBalances({ memberId, book: filters.book, first: BALANCES_PAGE }),
    );
    failure.value = result.failure;
    balances.value = result.failure ? [] : (result.data.data ?? []);
    if (!result.failure) await loadEntries();
    loading.value = false;
  }

  function goTo(page: number) {
    pages.page.value = page;
    return loadEntries();
  }

  return { filters, balances, entries, loading, busy, searched, invalidMember, failure, pages, search, goTo };
}
