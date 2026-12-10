<script setup lang="ts">
/**
 * XUI-31: one level of the book. Its props are plain values, so a redraw of the book re-renders
 * only the rows that changed. The depth bar is scaled, not resized, so it never touches layout.
 */
defineProps<{
  price: string;
  qty: string;
  total: string;
  depth: number;
  flash: number;
  arrow: string;
  priceClass: string;
  barClass: string;
}>();
</script>

<template>
  <li class="relative grid h-5 grid-cols-3 items-center num text-xs whitespace-nowrap">
    <span
      class="absolute inset-0 origin-right"
      :class="barClass"
      :style="{ transform: `scaleX(${Math.min(depth, 1)})` }"
    />
    <span v-if="flash" :key="flash" class="book-flash absolute inset-0" :class="barClass" />
    <span class="relative" :class="priceClass">{{ arrow }} {{ price }}</span>
    <span class="relative text-right">{{ qty }}</span>
    <span class="relative text-right text-muted-foreground">{{ total }}</span>
  </li>
</template>

<style scoped>
.book-flash {
  animation: book-flash 600ms ease-out forwards;
}
@keyframes book-flash {
  from {
    opacity: 1;
  }
  to {
    opacity: 0;
  }
}
@media (prefers-reduced-motion: reduce) {
  .book-flash {
    display: none;
  }
}
</style>
