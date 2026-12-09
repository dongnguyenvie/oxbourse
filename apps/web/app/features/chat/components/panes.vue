<script setup lang="ts">
import { computed } from 'vue';
import ChatInbox from './inbox.vue';

/**
 * WEB-56: the chat area. From 768 px the list and the conversation sit side
 * by side; on phones the list is the page and a conversation replaces it.
 * Fills the viewport above the phone tab bar so only the panes scroll.
 */
const props = defineProps<{ activeId?: string | null }>();
const open = computed(() => !!props.activeId);
</script>

<template>
  <div class="flex h-[calc(100dvh-4rem-env(safe-area-inset-bottom))] min-h-0 md:h-[100dvh]">
    <ChatInbox
      :active-id="activeId"
      class="w-full border-border md:flex md:w-80 md:shrink-0 md:border-r"
      :class="open ? 'hidden' : 'flex'"
    />
    <div class="min-w-0 flex-1 flex-col" :class="open ? 'flex' : 'hidden md:flex'">
      <slot />
    </div>
  </div>
</template>
