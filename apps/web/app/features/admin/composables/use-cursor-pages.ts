import { computed, ref } from 'vue';

/**
 * Page numbers over a cursor-paged API: remembers the `after` cursor that
 * opened each page, so Previous goes back without the API paging backwards.
 * A filter change calls `reset()`.
 */
export function useCursorPages() {
  const cursors = ref<(string | null)[]>([null]);
  const page = ref(1);
  const hasNext = ref(false);

  const after = computed(() => cursors.value[page.value - 1] ?? null);
  /** Pages known so far: the ones visited, plus one when the API says there is more. */
  const pageCount = computed(() => cursors.value.length);

  function received(pageInfo: { hasNextPage: boolean; endCursor?: string | null }) {
    hasNext.value = pageInfo.hasNextPage;
    cursors.value = cursors.value.slice(0, page.value);
    if (pageInfo.hasNextPage && pageInfo.endCursor) cursors.value.push(pageInfo.endCursor);
  }

  function reset() {
    cursors.value = [null];
    page.value = 1;
    hasNext.value = false;
  }

  return { page, pageCount, hasNext, after, received, reset };
}
