import { computed, onScopeDispose, ref, watch, type Ref } from 'vue';
import { previewFuturesOrder } from '~/core/api/__generated__/member/futures/futures';
import type {
  PreviewFuturesOrderRequest,
  PreviewFuturesOrderResponse,
} from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { maySubmit, previewKey, type PreviewBody } from '../preview-request';

/** A quote waits this long for the draft to stop changing, so typing sends one request (XUI-34). */
const DEBOUNCE_MS = 350;
/** An answer older than this is asked again while the draft is unchanged: the mark and balances move. */
const REFRESH_MS = 10_000;

/**
 * FUT-27, XUI-34: the quote of the draft from `previewFuturesOrder`: the holds, the percentage
 * size and the refusal, which the form shows instead of a local estimate. `body` is the complete
 * request, `null` while the draft cannot be quoted; `context` is whatever else the quote depends
 * on (symbol, position mode, balance, open position): a change of either asks again. The last
 * answer wins: an older answer never replaces the quote of a newer draft, and while a newer
 * quote is on its way the shown one is `stale` and cannot be submitted. A failed preview is its
 * own state and never falls back to a client-side check.
 */
export function useOrderPreview(body: Ref<PreviewBody | null>, context: Ref<string>, enabled: Ref<boolean>) {
  const status = ref<'idle' | 'loading' | 'ready' | 'failed'>('idle');
  const quote = ref<PreviewFuturesOrderResponse | null>(null);
  const quoteKey = ref<string | null>(null);
  const failure = ref<ApiFailure | null>(null);
  const currentKey = computed(() => (body.value ? previewKey(body.value, context.value) : null));
  let timer: ReturnType<typeof setTimeout> | null = null;
  let asked = 0;

  function clear() {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  }

  async function run(request: PreviewBody, key: string) {
    const id = ++asked;
    if (quoteKey.value !== key) status.value = 'loading';
    try {
      const out = await previewFuturesOrder(request as PreviewFuturesOrderRequest);
      if (id !== asked) return;
      quote.value = out;
      quoteKey.value = key;
      failure.value = null;
      status.value = 'ready';
      schedule(REFRESH_MS);
    } catch (e) {
      if (id !== asked) return;
      failure.value = errorFailure(e);
      quote.value = null;
      quoteKey.value = null;
      status.value = 'failed';
    }
  }

  function schedule(delay: number) {
    clear();
    if (!enabled.value || !body.value || !currentKey.value) return;
    const request = body.value;
    const key = currentKey.value;
    timer = setTimeout(() => void run(request, key), delay);
  }

  /** Asks again now (after an order, a reconnect or a failed preview). */
  function refresh() {
    clear();
    if (!enabled.value || !body.value || !currentKey.value) return;
    void run(body.value, currentKey.value);
  }

  watch(
    [currentKey, enabled],
    () => {
      asked++; // whatever is in flight answers an older draft
      clear();
      if (!enabled.value || !currentKey.value) {
        status.value = 'idle';
        quote.value = null;
        quoteKey.value = null;
        failure.value = null;
        return;
      }
      status.value = 'loading';
      schedule(DEBOUNCE_MS);
    },
    { immediate: true },
  );
  onScopeDispose(() => {
    asked++;
    clear();
  });

  /** A quote exists but is not of the current draft: shown dimmed, never submitted. */
  const stale = computed(() => quote.value !== null && quoteKey.value !== currentKey.value);
  const canSubmit = computed(() =>
    maySubmit({
      status: status.value,
      quoteKey: quoteKey.value,
      currentKey: currentKey.value,
      quote: quote.value,
    }),
  );

  return { status, quote, failure, stale, canSubmit, refresh };
}
