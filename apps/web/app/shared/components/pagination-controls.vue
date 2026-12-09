<script setup lang="ts">
import { ChevronLeft, ChevronRight } from 'lucide-vue-next';
import { computed } from 'vue';

/**
 * Ant Design's pagination shape: numbered pages with an outlined current
 * page, collapsing to an ellipsis once there are too many to show. Four
 * screens in this app hand-rolled a plain "Page X of Y" + Previous/Next pair
 * before this — same `page`/`pageCount` shape every time, so it's one
 * component rather than four near-identical blocks.
 */
const props = withDefaults(
  defineProps<{
    page: number;
    pageCount: number;
    total?: number | null;
    /** Already-translated total line, e.g. t('admin.support.total', { count }). */
    totalLabel?: string | null;
    disabled?: boolean;
    siblingCount?: number;
    /**
     * Overrides the Next button's disabled state. Some callers only know a
     * page exists once they've fetched it, so `page < pageCount` alone can't
     * be trusted to mean "there is a next page".
     */
    nextDisabled?: boolean | null;
  }>(),
  { total: null, totalLabel: null, disabled: false, siblingCount: 1, nextDisabled: null },
);

const emit = defineEmits<{ 'update:page': [page: number] }>();

/**
 * First page, last page, and a window around the current page — the rest
 * collapse into a single ellipsis per side. `'ellipsis-start'` /
 * `'ellipsis-end'` need distinct keys since both can render in the same list.
 */
const pageItems = computed<(number | 'ellipsis-start' | 'ellipsis-end')[]>(() => {
  const total = props.pageCount;
  const current = props.page;
  const windowSize = props.siblingCount * 2 + 5; // first + last + current + 2 siblings + 2 ellipses

  if (total <= windowSize) {
    return Array.from({ length: total }, (_, i) => i + 1);
  }

  const start = Math.max(2, current - props.siblingCount);
  const end = Math.min(total - 1, current + props.siblingCount);
  const items: (number | 'ellipsis-start' | 'ellipsis-end')[] = [1];

  if (start > 2) items.push('ellipsis-start');
  for (let p = start; p <= end; p++) items.push(p);
  if (end < total - 1) items.push('ellipsis-end');

  items.push(total);
  return items;
});

function go(page: number) {
  if (page < 1 || page > props.pageCount || page === props.page || props.disabled) return;
  emit('update:page', page);
}
</script>

<template>
  <nav
    v-if="pageCount > 1"
    class="flex flex-wrap items-center justify-between gap-3"
    :aria-label="$t('pagination.label')"
  >
    <p v-if="total != null" class="text-sm text-muted-foreground">
      {{ totalLabel ?? $t('pagination.total', { count: total }) }}
    </p>

    <div class="flex items-center gap-3">
      <ul class="flex items-center gap-1">
        <li>
          <button
            type="button"
            class="flex size-8 items-center justify-center rounded-md border border-border hover:bg-muted disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
            :disabled="page <= 1 || disabled"
            :aria-label="$t('pagination.previous')"
            @click="go(page - 1)"
          >
            <ChevronLeft class="size-4" />
          </button>
        </li>

        <li v-for="item in pageItems" :key="item">
          <span
            v-if="typeof item !== 'number'"
            class="flex size-8 items-center justify-center text-sm text-muted-foreground"
          >
            &hellip;
          </span>
          <button
            v-else
            type="button"
            class="flex size-8 items-center justify-center rounded-md border text-sm tabular-nums disabled:cursor-not-allowed"
            :class="
              item === page
                ? 'border-primary text-primary font-medium'
                : 'border-transparent hover:border-border hover:bg-muted'
            "
            :disabled="disabled"
            :aria-current="item === page ? 'page' : undefined"
            :aria-label="$t('pagination.page', { page: item })"
            @click="go(item)"
          >
            {{ item }}
          </button>
        </li>

        <li>
          <button
            type="button"
            class="flex size-8 items-center justify-center rounded-md border border-border hover:bg-muted disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
            :disabled="nextDisabled ?? (page >= pageCount || disabled)"
            :aria-label="$t('pagination.next')"
            @click="go(page + 1)"
          >
            <ChevronRight class="size-4" />
          </button>
        </li>
      </ul>

      <!-- Ant Design's "quick jumper": optional, so callers without a large
           enough page count to need it can leave it unused. -->
      <slot name="jumper" />
    </div>
  </nav>
</template>
