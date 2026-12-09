<script setup lang="ts">
import { useChatInbox } from '../composables/use-chat-inbox';
import { MessageCircle } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { computed } from 'vue';
import { NuxtLink } from '#components';
import ChatConversationList from './conversation-list.vue';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedInlineError from '~/shared/components/inline-error.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';

/** The conversation list pane (WEB-56): the whole screen on phones, the left pane from 768 px. */
defineProps<{ activeId?: string | null }>();

const inbox = useChatInbox();
/**
 * QA-17: a conversation without messages is not in the list (CHA-21), but
 * while it is open it heads the list, highlighted, instead of the empty state.
 */
const items = computed(() => {
  const opened = inbox.opened.value;
  if (!opened || inbox.items.value.some((item) => item.id === opened.id)) return inbox.items.value;
  return [opened, ...inbox.items.value];
});
</script>

<template>
  <div class="flex min-h-0 flex-col">
    <h1 class="px-4 pb-2 pt-4 text-2xl font-extrabold md:pt-6">{{ $t('chat.title') }}</h1>
    <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-4">
      <div v-if="inbox.status.value === 'loading'" class="flex flex-col gap-3 px-2 pt-2">
        <div v-for="n in 6" :key="n" class="flex items-center gap-3">
          <Skeleton class="size-13 rounded-full" />
          <div class="flex flex-1 flex-col gap-2">
            <Skeleton class="h-4 w-1/3" />
            <Skeleton class="h-3 w-2/3" />
          </div>
        </div>
      </div>
      <SharedLoadError v-else-if="inbox.status.value === 'error'" @retry="inbox.refresh" />
      <SharedEmptyState
        v-else-if="!items.length"
        :icon="MessageCircle"
        :title="$t('chat.empty.title')"
        :description="$t('chat.empty.body')"
      >
        <Button as-child variant="outline" class="rounded-full">
          <NuxtLink :to="ROUTES.app.members">{{ $t('chat.empty.action') }}</NuxtLink>
        </Button>
      </SharedEmptyState>
      <template v-else>
        <SharedInlineError
          v-if="inbox.refreshError.value"
          :failure="inbox.refreshError.value"
          @retry="inbox.refresh"
        />
        <ChatConversationList :items="items" :active-id="activeId" />
        <Button
          v-if="inbox.hasMore.value"
          variant="ghost"
          size="sm"
          class="mt-2 w-full rounded-full"
          :disabled="inbox.loadingMore.value"
          @click="inbox.loadMore"
        >
          {{ $t('chat.loadMore') }}
        </Button>
        <SharedInlineError
          v-if="inbox.loadMoreError.value"
          :failure="inbox.loadMoreError.value"
          @retry="inbox.loadMore"
        />
      </template>
    </div>
  </div>
</template>
