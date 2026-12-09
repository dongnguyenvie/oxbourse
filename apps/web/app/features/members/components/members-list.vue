<script setup lang="ts">
import { MessageCircle, Users } from 'lucide-vue-next';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import { useMembers } from '../composables/use-members';
import { useMessageMember } from '../composables/use-message-member';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedInlineError from '~/shared/components/inline-error.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import { Avatar, AvatarFallback, AvatarImage } from '~/shared/ui/avatar';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';

/** The member directory: photo and name, and Message to open the conversation. */
const directory = useMembers();
const messaging = useMessageMember();
const chatError = useErrorMessage('chat');

async function message(memberId: string) {
  const failure = await messaging.message(memberId);
  if (failure) pushAlert(chatError(failure), { status: 'error' });
}
</script>

<template>
  <div v-if="directory.status.value === 'loading'" class="flex flex-col gap-3">
    <div v-for="n in 6" :key="n" class="flex items-center gap-3">
      <Skeleton class="size-13 rounded-full" />
      <Skeleton class="h-4 w-1/3" />
    </div>
  </div>
  <SharedLoadError v-else-if="directory.status.value === 'error'" @retry="directory.refresh" />
  <SharedEmptyState
    v-else-if="!directory.items.value.length"
    :icon="Users"
    :title="$t('members.empty.title')"
    :description="$t('members.empty.body')"
  />
  <template v-else>
    <ul class="flex flex-col">
      <li v-for="member in directory.items.value" :key="member.id" class="flex items-center gap-3 py-2.5">
        <Avatar class="size-13 shrink-0">
          <AvatarImage v-if="member.photoUrl" :src="member.photoUrl" :alt="member.name" />
          <AvatarFallback>{{ member.name[0] }}</AvatarFallback>
        </Avatar>
        <span class="min-w-0 flex-1 truncate text-15 font-bold">{{ member.name }}</span>
        <Button
          variant="outline"
          size="sm"
          class="shrink-0 rounded-full"
          :disabled="!!messaging.busyId.value"
          @click="message(member.id)"
        >
          <MessageCircle class="size-4" />
          {{ $t('members.message') }}
        </Button>
      </li>
    </ul>
    <Button
      v-if="directory.hasMore.value"
      variant="ghost"
      size="sm"
      class="mt-2 w-full rounded-full"
      :disabled="directory.loadingMore.value"
      @click="directory.loadMore"
    >
      {{ $t('chat.loadMore') }}
    </Button>
    <SharedInlineError
      v-if="directory.loadMoreError.value"
      :failure="directory.loadMoreError.value"
      @retry="directory.loadMore"
    />
  </template>
</template>
