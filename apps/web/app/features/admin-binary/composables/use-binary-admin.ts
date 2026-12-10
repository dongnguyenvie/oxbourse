import type {
  AdminBinaryPoolResponse,
  AdminBinaryRound,
  AdminBinarySymbol,
  AdminUpdateBinarySymbolRequest,
} from '~/core/api/__generated__/admin/models';
import {
  adminBinaryPool,
  adminListBinaryRounds,
  adminBinarySymbols,
  adminUpdateBinarySymbol,
} from '~/core/api/__generated__/admin/admin-binary/admin-binary';
import { adminCall, useCursorPages } from '~/features/admin';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { reactive, ref } from 'vue';

export type BinarySymbolRow = AdminBinarySymbol;
export type BinaryRoundRow = AdminBinaryRound;
export type BinaryPool = AdminBinaryPoolResponse;
export type BinarySymbolEdit = AdminUpdateBinarySymbolRequest;

const PAGE_SIZE = 25;

/** The round statuses of the browser (BIN-18). */
export const ROUND_STATUSES = ['scheduled', 'open', 'locked', 'settling', 'settled', 'void'] as const;

/**
 * Binary symbols, the round browser and the pool P&L (XAD-20, XAD-23..25). Each load and the
 * save keep their own failure, so one that succeeds never hides another's error (XAD-35).
 */
export function useBinaryAdmin() {
  const symbolsFailure = ref<ApiFailure | null>(null);
  const roundsFailure = ref<ApiFailure | null>(null);
  const poolFailure = ref<ApiFailure | null>(null);
  const saveFailure = ref<ApiFailure | null>(null);

  const symbols = ref<BinarySymbolRow[]>([]);
  const symbolsLoading = ref(true);
  const saving = ref(false);

  async function loadSymbols() {
    const result = await adminCall(() => adminBinarySymbols());
    symbolsLoading.value = false;
    symbolsFailure.value = result.failure;
    symbols.value = result.failure ? [] : result.data.symbols;
  }

  /** The edited symbol, or the failure (`VALIDATION_FAILED`, `PERMISSION_REQUIRED`), also kept in `saveFailure`. */
  async function saveSymbol(id: string, edit: BinarySymbolEdit): Promise<ActionResult<BinarySymbolRow>> {
    saving.value = true;
    const result = await adminCall(() => adminUpdateBinarySymbol(id, edit));
    saving.value = false;
    saveFailure.value = result.failure;
    if (result.failure) return result;
    const saved = result.data.symbol;
    symbols.value = symbols.value.map((row) => (row.id === saved.id ? saved : row));
    return { data: saved, failure: null };
  }

  const roundFilters = reactive<{ symbol: string | null; status: string | null }>({
    symbol: null,
    status: null,
  });
  const rounds = ref<BinaryRoundRow[]>([]);
  const roundsLoading = ref(true);
  const roundsBusy = ref(false);
  const roundPages = useCursorPages();

  async function loadRounds() {
    roundsBusy.value = true;
    const result = await adminCall(() =>
      adminListBinaryRounds({
        first: PAGE_SIZE,
        after: roundPages.after.value ?? undefined,
        symbol: roundFilters.symbol ?? undefined,
        status: roundFilters.status ?? undefined,
      }),
    );
    roundsBusy.value = false;
    roundsLoading.value = false;
    roundsFailure.value = result.failure;
    if (result.failure) {
      rounds.value = [];
      return;
    }
    rounds.value = result.data.data;
    roundPages.received(result.data.pageInfo);
  }

  function searchRounds() {
    roundPages.reset();
    return loadRounds();
  }

  function roundsGoTo(page: number) {
    roundPages.page.value = page;
    return loadRounds();
  }

  const poolFilters = reactive<{ book: 'real' | 'paper'; days: number }>({ book: 'real', days: 30 });
  const pool = ref<BinaryPool | null>(null);
  const poolLoading = ref(true);

  async function loadPool() {
    poolLoading.value = true;
    const result = await adminCall(() => adminBinaryPool({ book: poolFilters.book, days: poolFilters.days }));
    poolLoading.value = false;
    poolFailure.value = result.failure;
    pool.value = result.failure ? null : result.data;
  }

  return {
    symbolsFailure,
    roundsFailure,
    poolFailure,
    saveFailure,
    symbols,
    symbolsLoading,
    saving,
    loadSymbols,
    saveSymbol,
    roundFilters,
    rounds,
    roundsLoading,
    roundsBusy,
    roundPages,
    searchRounds,
    roundsGoTo,
    poolFilters,
    pool,
    poolLoading,
    loadPool,
  };
}
