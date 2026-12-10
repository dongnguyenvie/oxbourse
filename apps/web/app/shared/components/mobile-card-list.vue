<script setup lang="ts" generic="T">
/**
 * XUI-30: a wide list as one card per row below `sm`; the caller renders its table from `sm` up.
 * Rows are separated by a rule, or boxed with `boxed`. The default slot is the row's lines; the
 * `action` slot is a button beside them.
 */
defineProps<{ items: readonly T[]; itemKey: (item: T) => string; boxed?: boolean }>();
defineSlots<{ default(props: { item: T }): unknown; action?(props: { item: T }): unknown }>();
</script>

<template>
  <ul class="flex flex-col sm:hidden" :class="{ 'gap-2': boxed }">
    <li
      v-for="item in items"
      :key="itemKey(item)"
      class="flex items-center justify-between gap-3"
      :class="boxed ? 'rounded-lg border border-border p-3' : 'border-t border-border py-2 first:border-t-0'"
    >
      <div class="flex min-w-0 flex-1 flex-col" :class="boxed ? 'gap-2' : 'gap-1'">
        <slot :item="item" />
      </div>
      <slot name="action" :item="item" />
    </li>
  </ul>
</template>
