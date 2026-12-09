<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { ChatMessageKind } from '~/core/api/__generated__/member/models';
import { countLabel, type ChatConversationItem } from '../chat-types';
import { useI18n } from '#imports';
import { NuxtLink } from '#components';
import { useFormat } from '~/shared/composables/use-format';
import { Avatar, AvatarFallback, AvatarImage } from '~/shared/ui/avatar';

/**
 * CHA-21, CHA-22: conversations with at least one message, latest first —
 * photo, name, last message, time and unread count. Used by the chat pages.
 */
defineProps<{ items: ChatConversationItem[]; activeId?: string | null }>();

const { t } = useI18n();
const fmt = useFormat();

const KIND_PREVIEW: Partial<Record<ChatMessageKind, string>> = {
  [ChatMessageKind.PHOTO]: 'chat.photoMessage',
};

/**
 * ≤ 100 characters; a photo reads "📷 Photo"; mine starts with "You:". An unsent
 * last message reads "Message unsent" (CHA-91), in italics.
 */
function preview(item: ChatConversationItem): string {
  const last = item.lastMessage;
  if (!last) return t('chat.newConversationPreview');
  if (last.unsentAt) return t('chat.unsentMessage');
  const kindKey = KIND_PREVIEW[last.kind];
  const body = kindKey ? t(kindKey) : (last.text ?? '').slice(0, 100);
  return last.mine ? t('chat.youSaid', { text: body }) : body;
}

/** Today: the time; this week: the weekday; older: the date. */
function when(iso: string | null | undefined): string {
  if (!iso) return '';
  const date = new Date(iso);
  const now = new Date();
  if (date.toDateString() === now.toDateString()) {
    return fmt.time(date);
  }
  const days = (now.getTime() - date.getTime()) / 86_400_000;
  return fmt.custom(date, days < 6 ? { weekday: 'short' } : { day: 'numeric', month: 'short' });
}
</script>

<template>
  <ul class="flex flex-col">
    <li v-for="item in items" :key="item.id">
      <NuxtLink
        :to="ROUTES.app.chatDetail(item.id)"
        class="flex items-center gap-3 rounded-lg px-2 py-2.5 transition-colors hover:bg-muted"
        :class="{ 'bg-accent hover:bg-accent': item.id === activeId }"
        :aria-current="item.id === activeId ? 'page' : undefined"
      >
        <Avatar class="size-13 shrink-0">
          <AvatarImage v-if="item.other.photoUrl" :src="item.other.photoUrl" :alt="item.other.name ?? ''" />
          <AvatarFallback>{{ item.other.name?.[0] ?? '' }}</AvatarFallback>
        </Avatar>
        <span class="min-w-0 flex-1">
          <span class="block truncate text-15 font-bold">{{ item.other.name ?? $t('chat.someone') }}</span>
          <span
            class="mt-0.5 block truncate text-13"
            :class="[
              item.unreadCount ? 'font-bold text-foreground' : 'text-muted-foreground',
              { italic: item.lastMessage?.unsentAt },
            ]"
          >
            {{ preview(item) }}
          </span>
        </span>
        <span class="flex shrink-0 flex-col items-end gap-1 self-start pt-1">
          <span class="text-2xs text-muted-foreground">{{ when(item.lastMessageAt) }}</span>
          <span
            v-if="item.unreadCount"
            class="flex h-5 min-w-5 items-center justify-center rounded-full bg-brand px-1.5 text-2xs font-extrabold text-white"
            :aria-label="$t('chat.unread', { count: item.unreadCount }, item.unreadCount)"
          >
            {{ countLabel(item.unreadCount) }}
          </span>
        </span>
      </NuxtLink>
    </li>
  </ul>
</template>
