<script setup lang="ts">
defineProps<{ ok: boolean; label: string }>();
</script>

<template>
  <span
    class="rounded px-2 py-1 text-sm font-medium"
    :class="ok ? 'bg-green-100 text-green-800' : 'bg-red-100 text-red-800'"
    >{{ label }}</span
  >
</template>
