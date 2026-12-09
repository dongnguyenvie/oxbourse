import { useDebounceFn, useDocumentVisibility, useEventListener } from '@vueuse/core';
import { onAppEvent } from '~/core/events/app-events';
import { useRealtimeEvent } from '~/core/api/realtime';
import { emitChatEvent } from '../chat-events';
import { useChatInbox } from './use-chat-inbox';
import { onBeforeUnmount, onMounted, watch, watchEffect } from 'vue';
import { useTitlePrefix } from '~/shared/composables/use-title-prefix';

/**
 * Live chat for the whole member app (CHA-13, CHA-15): the `messageAdded` and
 * `messageUnsent` (CHA-92) realtime events for every conversation keep the list, the
 * unread badge and the open conversation current. After a reconnect, a tab
 * focus everything is refetched, because no event is
 * assumed delivered. The unread count also leads the tab title. Called once,
 * from `ChatListener` in the app layout.
 */
export function useMessageEvents() {
  const inbox = useChatInbox();

  // Raised by safety (SAF-3), which never imports the inbox.
  onAppEvent('user.blocked', ({ userId }) => {
    for (const conversation of inbox.items.value.filter((item) => item.otherUserId === userId)) {
      inbox.remove(conversation.id);
    }
  });

  // Focus and visibility often fire together; one refetch is enough.
  const resync = useDebounceFn(() => {
    void inbox.refresh();
    emitChatEvent({ type: 'resync' });
  }, 300);

  // Events missed while the socket was down are not replayed: refetch when it comes back.
  useRealtimeEvent(
    'messageAdded',
    (event) => {
      const message = event.data.message;
      // A conversation's first message: it is not in the list yet, so refetch it.
      if (!inbox.applyMessage(message).known) void inbox.refresh();
      emitChatEvent({ type: 'message', message });
    },
    () => void resync(),
  );

  // CHA-92: the placeholder replaces the message by id, in the list preview and the open conversation.
  useRealtimeEvent('messageUnsent', (event) => {
    const message = event.data.message;
    inbox.applyUnsent(message);
    emitChatEvent({ type: 'unsent', message });
  });

  onMounted(() => void inbox.refresh());

  useEventListener(window, 'focus', () => void resync());
  useEventListener(window, 'online', () => void resync());
  const visibility = useDocumentVisibility();
  watch(visibility, (state) => {
    if (state === 'visible') void resync();
  });

  const titlePrefix = useTitlePrefix();
  watchEffect(() => (titlePrefix.value = inbox.unreadLabel.value ? `(${inbox.unreadLabel.value})` : ''));
  onBeforeUnmount(() => (titlePrefix.value = ''));
}
