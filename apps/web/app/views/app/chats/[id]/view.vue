<script setup lang="ts">
import { ChatConversation, ChatPanes } from '~/features/chat';

/** One conversation inside the chat panes (web.md Chat, CHA-20..23). */
defineProps<{ id: string }>();
</script>

<template>
  <ChatPanes :active-id="id">
    <ChatConversation :key="id" :conversation-id="id" />
  </ChatPanes>
</template>
