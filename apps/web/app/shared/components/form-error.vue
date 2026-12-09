<script setup lang="ts">
// ENG-145: a field's or a form's error, under the field or above the submit
// button. Renders nothing without a message. A failed refetch under rows is
// `SharedInlineError`, a failed load with nothing to show `SharedLoadError`.
defineProps<{ message?: string | null; id?: string; center?: boolean }>();
</script>

<template>
  <p v-if="message" :id="id" class="text-sm text-destructive" :class="{ 'text-center': center }" role="alert">
    {{ message }}
  </p>
</template>
