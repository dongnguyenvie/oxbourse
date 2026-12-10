import { BinaryRoundStatus } from '@repo/core';
import { computed, onScopeDispose, ref, watch } from 'vue';
import { listBinaryRounds } from '~/core/api/__generated__/member/binary/binary';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useRealtimeEvent, useRealtimeStream } from '~/core/api/realtime';
import { isGapOf, mergeRound } from '../binary-merge';
import { roundStreamName, type BinaryRoundRow } from '../binary-types';

const PAGE = 20;

const byOpensAtDesc = (a: BinaryRoundRow, b: BinaryRoundRow) => Date.parse(b.opensAt) - Date.parse(a.opensAt);

/**
 * XUI-3, BIN-24, BIN-25: the rounds of one binary symbol. The newest page comes from
 * `listBinaryRounds`, every change after it (status and stake totals) from the public
 * `binary.round.<SYMBOL>` stream (frames carry the `listBinaryRounds` item and are never conflated); a
 * `gap` notice or a reconnect refetches, since the stream does not replay what it missed (XUI-26).
 * The symbol may change (round-length tab): the stream and the list move with it.
 */
export function useBinaryRounds(code: () => string | null) {
  const rounds = ref<BinaryRoundRow[]>([]);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let generation = 0;
  let stopStream: (() => void) | null = null;
  let held: BinaryRoundRow[] | null = null;

  function upsert(round: BinaryRoundRow) {
    const next = rounds.value.filter((r) => r.id !== round.id);
    next.push(
      mergeRound(
        rounds.value.find((r) => r.id === round.id),
        round,
      ),
    );
    rounds.value = next.sort(byOpensAtDesc).slice(0, PAGE * 2);
  }

  async function refresh() {
    const mine = ++generation;
    const symbol = code();
    if (!symbol) return;
    loading.value = true;
    failure.value = null;
    held = [];
    try {
      const page = await listBinaryRounds({ symbol, first: PAGE });
      if (mine !== generation) return;
      rounds.value = [...(page.data ?? [])].sort(byOpensAtDesc);
    } catch (e) {
      if (mine !== generation) return;
      failure.value = errorFailure(e);
    } finally {
      if (mine === generation) {
        const queued = held ?? [];
        held = null;
        queued.forEach(upsert);
        loading.value = false;
      }
    }
  }

  watch(
    code,
    (symbol) => {
      stopStream?.();
      stopStream = null;
      rounds.value = [];
      if (!symbol) return;
      stopStream = useRealtimeStream<BinaryRoundRow>(
        roundStreamName(symbol),
        (round) => {
          if (round.symbol !== code()) return;
          if (held) held.push(round);
          else upsert(round);
        },
        () => void refresh(),
      );
      void refresh();
    },
    { immediate: true },
  );

  useRealtimeEvent('gap', (event) => {
    const symbol = code();
    if (symbol && isGapOf(event, roundStreamName(symbol))) void refresh();
  });

  onScopeDispose(() => {
    generation += 1;
    stopStream?.();
    stopStream = null;
  });

  /** The round that takes bets now (BIN-2): the newest `open` one. */
  const openRound = computed(() => rounds.value.find((r) => r.status === BinaryRoundStatus.OPEN) ?? null);
  /** The round that is live: locked at its open price, waiting for its close (BIN-2). */
  const liveRound = computed(
    () =>
      rounds.value.find(
        (r) => r.status === BinaryRoundStatus.LOCKED || r.status === BinaryRoundStatus.SETTLING,
      ) ?? null,
  );
  /** Finished rounds, newest first. */
  const history = computed(() =>
    rounds.value.filter((r) => r.status === BinaryRoundStatus.SETTLED || r.status === BinaryRoundStatus.VOID),
  );

  return { rounds, openRound, liveRound, history, loading, failure, refresh };
}
