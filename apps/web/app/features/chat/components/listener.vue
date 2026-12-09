<script setup lang="ts">
import { useMessageEvents } from '../composables/use-message-events';

/** Live chat for the whole member app (CHA-13, CHA-15), mounted once in the app layout. */
useMessageEvents();
</script>

<template>
  <span class="hidden" />
</template>
