import { conversations, unreadSummary } from '~/core/api/__generated__/member/chats/chats';
import { errorFailure } from '~/core/api/api-errors';
import {
  CONVERSATIONS_PAGE,
  countLabel,
  type ChatConversationItem,
  type ChatMessageItem,
} from '../chat-types';
import { storeToRefs } from 'pinia';
import { useChatStore } from '../chat-store';
import { computed } from 'vue';

/**
 * The member's conversation list (CHA-21..23) and unread badge (CHA-20),
 * shared by the chat pages, the nav and the
 * tab title. One `messageAdded` realtime event for all conversations
 * (`ChatListener` in the app layout) keeps it live; it is refetched on
 * reconnect and tab focus, since no event is assumed
 * delivered (CHA-15).
 */
export function useChatInbox() {
  const { items, cursor, status, loadingMore, loadMoreError, refreshError, unread, activeId, opened } =
    storeToRefs(useChatStore());

  async function refresh() {
    if (!items.value.length) status.value = 'loading';
    let page: Awaited<ReturnType<typeof conversations>>;
    try {
      page = await conversations({ first: CONVERSATIONS_PAGE });
    } catch (error) {
      void refreshUnread();
      if (!items.value.length) status.value = 'error';
      else refreshError.value = errorFailure(error);
      return;
    }
    void refreshUnread();
    refreshError.value = null;
    // A refetch starts over from the first page; older pages load again on demand.
    items.value = page.data ?? [];
    cursor.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
    status.value = 'ready';
  }

  async function loadMore() {
    if (!cursor.value || loadingMore.value) return;
    loadingMore.value = true;
    loadMoreError.value = null;
    try {
      const page = await conversations({ first: CONVERSATIONS_PAGE, after: cursor.value });
      const held = new Set(items.value.map((item) => item.id));
      items.value = [...items.value, ...(page.data ?? []).filter((item) => !held.has(item.id))];
      cursor.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
    } catch (error) {
      loadMoreError.value = errorFailure(error);
    } finally {
      loadingMore.value = false;
    }
  }

  async function refreshUnread() {
    try {
      unread.value = await unreadSummary();
    } catch {
      // The badge keeps its last count; the next refetch corrects it.
    }
  }

  /**
   * A live message: its conversation moves to the top with the new preview,
   * and counts as unread unless it is mine or on screen. A conversation not
   * in the list yet (its first message) means a refetch.
   */
  function applyMessage(message: ChatMessageItem): { known: boolean } {
    const current = items.value.find((item) => item.id === message.conversationId);
    if (!current) return { known: false };
    const onScreen =
      activeId.value === message.conversationId &&
      document.visibilityState === 'visible' &&
      document.hasFocus();
    const counts = !message.mine && !onScreen;
    const sameMessage = current.lastMessage?.id === message.id;
    const updated: ChatConversationItem = {
      ...current,
      lastMessage: message,
      lastMessageAt: message.createdAt,
      unreadCount: counts && !sameMessage ? current.unreadCount + 1 : current.unreadCount,
    };
    items.value = [updated, ...items.value.filter((item) => item.id !== message.conversationId)];
    if (counts && !sameMessage) {
      unread.value = {
        conversations: unread.value.conversations + (current.unreadCount ? 0 : 1),
        messages: unread.value.messages + 1,
      };
    }
    return { known: true };
  }

  /**
   * CHA-91, CHA-92: an unsent message. As the last message it previews as
   * "Message unsent"; one from the other member no longer counts as unread,
   * so the counts are refetched.
   */
  function applyUnsent(message: ChatMessageItem) {
    const current = items.value.find((item) => item.id === message.conversationId);
    if (current?.lastMessage?.id === message.id) {
      items.value = items.value.map((item) =>
        item.id === message.conversationId ? { ...item, lastMessage: message } : item,
      );
    }
    if (!message.mine && current?.unreadCount) void refresh();
  }

  /** After `markConversationRead`: nothing left unread in it. */
  function markedRead(conversationId: string) {
    const current = items.value.find((item) => item.id === conversationId);
    if (current?.unreadCount) {
      items.value = items.value.map((item) =>
        item.id === conversationId ? { ...item, unreadCount: 0 } : item,
      );
    }
    void refreshUnread();
  }

  /** CHA-24..29: a closed conversation leaves the list without a word. */
  function remove(conversationId: string) {
    items.value = items.value.filter((item) => item.id !== conversationId);
    if (opened.value?.id === conversationId) opened.value = null;
    void refreshUnread();
  }

  return {
    items,
    status,
    loadingMore,
    loadMoreError,
    refreshError,
    hasMore: computed(() => !!cursor.value),
    unread,
    unreadLabel: computed(() => (unread.value.messages ? countLabel(unread.value.messages) : null)),
    activeId,
    opened,
    refresh,
    loadMore,
    refreshUnread,
    applyMessage,
    applyUnsent,
    markedRead,
    remove,
  };
}
