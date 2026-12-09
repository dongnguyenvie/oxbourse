import { defineStore } from 'pinia';
import type { ChatUnreadSummary } from '~/core/api/__generated__/member/models';
import type { ApiFailure } from '~/core/api/api-errors';
import type { ChatConversationItem } from './chat-types';

/** State behind `useChatInbox` (CHA-20..23), shared by every screen that shows the list or the badge. */
export const useChatStore = defineStore('chat', {
  state: () => ({
    items: [] as ChatConversationItem[],
    cursor: null as string | null,
    status: 'loading' as 'loading' | 'ready' | 'error',
    loadingMore: false,
    /** ENG-100: a failed page or refetch keeps the rows on screen and says so. */
    loadMoreError: null as ApiFailure | null,
    refreshError: null as ApiFailure | null,
    unread: { conversations: 0, messages: 0 } as ChatUnreadSummary,
    /** The conversation on screen, whose new messages are read rather than counted. */
    activeId: null as string | null,
    /** The open conversation as loaded, so the list can show it before its first message (CHA-21). */
    opened: null as ChatConversationItem | null,
  }),
});
