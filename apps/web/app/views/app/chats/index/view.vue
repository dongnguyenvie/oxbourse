<script setup lang="ts">
import { MessagesSquare } from 'lucide-vue-next';
import { useHead, useI18n } from '#imports';
import { ChatPanes } from '~/features/chat';
import SharedEmptyState from '~/shared/components/empty-state.vue';

const { t } = useI18n();
useHead({ title: () => t('chat.title') });
</script>

<template>
  <ChatPanes>
    <SharedEmptyState
      :icon="MessagesSquare"
      :title="$t('chat.pick.title')"
      :description="$t('chat.pick.body')"
      class="m-auto"
    />
  </ChatPanes>
</template>
