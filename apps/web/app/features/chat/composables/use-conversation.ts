import { ErrorCode, MESSAGE_LIMITS } from '@repo/core';
import {
  conversation as fetchConversation,
  createChatPhotoUpload,
  markConversationRead,
  messages as fetchMessagesPage,
  sendMessage,
  setTyping,
  unsendMessage,
} from '~/core/api/__generated__/member/chats/chats';
import { ChatMessageKind, ChatMessageStatus } from '~/core/api/__generated__/member/models';
import { useRealtimeEvent } from '~/core/api/realtime';
import { reportError } from '~/core/analytics/report-error';
import {
  apiFailure,
  errorFailure,
  WebErrorCode,
  type ActionResult,
  type ApiFailure,
} from '~/core/api/api-errors';
import { putWithProgress } from '~/features/photos';
import {
  CHAT_PHOTO_TYPE,
  CLOSED_CODES,
  MESSAGES_PAGE,
  SIGNED_URL_FRESH_MS,
  TYPING_SHOW_MS,
  TYPING_THROTTLE_MS,
  isAfter,
  newClientMessageId,
  type ChatBubble,
  type ChatConversationItem,
  type ChatMessageItem,
} from '../chat-types';
import { ChatPhotoError, resizeChatPhoto } from '../resize-chat-photo';
import { useChatInbox } from './use-chat-inbox';
import { onChatEvent } from '../chat-events';
import { computed, onBeforeUnmount, onMounted, ref, type Ref, watch } from 'vue';

/** One of my messages that the server has not confirmed yet (CHA-9). */
interface LocalMessage {
  clientMessageId: string;
  kind: ChatMessageKind;
  text: string | null;
  /** Photo: the file, kept for a retry, and its object URL for the bubble. */
  blob: Blob | null;
  previewUrl: string | null;
  /** Photo: set once the PUT succeeded, so a retry only resends the message. */
  uploadId: string | null;
  createdAt: string;
  state: 'pending' | 'failed';
  /** Why a send failed (`chat.errors.<CODE>`, ENG-96). */
  failure: ApiFailure | null;
}

function isClosed(failure: ApiFailure | null | undefined): boolean {
  return !!failure && CLOSED_CODES.includes(failure.code);
}

/** A service call as an `ActionResult`: the body, or the failure it threw. */
async function attempt<T>(call: () => Promise<T>): Promise<ActionResult<T>> {
  try {
    return { data: await call(), failure: null };
  } catch (error) {
    return { data: null, failure: errorFailure(error) };
  }
}

/**
 * One open conversation (CHA-5..19, WEB-59..65): history paged back 50 at a
 * time, optimistic sends keyed by `clientMessageId` with retry, photo sends
 * (resize → `createChatPhotoUpload` → PUT → `sendMessage`),
 * unsend (CHA-90) and live placeholders (CHA-92), the other
 * member's typing and read position, and marking read while `canRead` (the
 * newest message is on screen and the tab has focus). A conversation that
 * turns out closed calls `onClosed` and leaves the inbox, without a reason
 * (CHA-29).
 */
export function useConversation(
  conversationId: string,
  options: { canRead: Ref<boolean>; onClosed: () => void },
) {
  const inbox = useChatInbox();

  const conversation = ref<ChatConversationItem | null>(null);
  const status = ref<'loading' | 'ready' | 'error' | 'closed'>('loading');
  const messages = ref<ChatMessageItem[]>([]);
  const locals = ref<LocalMessage[]>([]);
  const hasOlder = ref(false);
  const loadingOlder = ref(false);
  /** ENG-100: an older page or a catch-up that failed; the messages on screen stay. */
  const loadMoreError = ref<ApiFailure | null>(null);
  const refreshError = ref<ApiFailure | null>(null);
  const otherTyping = ref(false);
  const otherLastReadId = ref<string | null>(null);

  function close() {
    if (status.value === 'closed') return;
    status.value = 'closed';
    inbox.remove(conversationId);
    options.onClosed();
  }

  function fetchMessages(variables: { before?: string; after?: string; first?: number }) {
    return attempt(() => fetchMessagesPage(conversationId, { first: MESSAGES_PAGE, ...variables }));
  }

  /** Inserts or replaces server messages, oldest first. */
  function upsert(incoming: ChatMessageItem[]) {
    if (!incoming.length) return;
    const byId = new Map(messages.value.map((message) => [message.id, message]));
    for (const message of incoming) byId.set(message.id, message);
    messages.value = [...byId.values()].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
    const confirmed = new Set(
      incoming.filter((message) => message.mine).map((message) => message.clientMessageId),
    );
    if (confirmed.size) dropLocals((local) => confirmed.has(local.clientMessageId));
  }

  function dropLocals(match: (local: LocalMessage) => boolean) {
    for (const local of locals.value)
      if (match(local) && local.previewUrl) URL.revokeObjectURL(local.previewUrl);
    locals.value = locals.value.filter((local) => !match(local));
  }

  /** The conversation header; resolves to the failure when it could not be loaded. */
  async function loadConversation(): Promise<ApiFailure | null> {
    const { data, failure } = await attempt(() => fetchConversation(conversationId));
    if (isClosed(failure)) close();
    if (!data) return failure;
    conversation.value = data.conversation;
    inbox.opened.value = data.conversation;
    const lastRead = data.conversation.otherLastReadMessageId ?? null;
    if (lastRead && isAfter(lastRead, otherLastReadId.value)) otherLastReadId.value = lastRead;
    return null;
  }

  /** Read through a function so TypeScript does not narrow it across awaits. */
  const gone = () => status.value === 'closed';

  async function refresh() {
    if (gone()) return;
    status.value = 'loading';
    const [failed, page] = await Promise.all([loadConversation(), fetchMessages({})]);
    if (gone()) return;
    if (isClosed(page.failure)) return close();
    if (failed || !page.data) {
      status.value = 'error';
      return;
    }
    upsert([...(page.data.data ?? [])].reverse());
    hasOlder.value = page.data.pageInfo.hasNextPage;
    status.value = 'ready';
  }

  /** CHA-23: the page before the oldest message shown. */
  async function loadMore() {
    const oldest = messages.value[0];
    if (!oldest || !hasOlder.value || loadingOlder.value) return;
    loadingOlder.value = true;
    loadMoreError.value = null;
    const { data, failure } = await fetchMessages({ before: oldest.id });
    loadingOlder.value = false;
    if (isClosed(failure)) return close();
    if (!data) {
      loadMoreError.value = failure;
      return;
    }
    upsert([...(data.data ?? [])].reverse());
    hasOlder.value = data.pageInfo.hasNextPage;
  }

  /** CHA-15: after a reconnect or focus, everything newer than the last known message. */
  async function catchUp() {
    if (status.value === 'closed') return;
    if (status.value !== 'ready') return refresh();
    const failed = await loadConversation();
    if (gone()) return;
    refreshError.value = failed;
    if (failed) return;
    for (let round = 0; round < 20; round += 1) {
      const newest = messages.value.at(-1);
      const { data, failure } = await fetchMessages(newest ? { after: newest.id } : {});
      if (isClosed(failure)) return close();
      if (!data) {
        refreshError.value = failure;
        return;
      }
      const page = data.data ?? [];
      upsert(newest ? page : [...page].reverse());
      if (!newest || !data.pageInfo.hasPreviousPage) return;
    }
  }

  // ── Sending ────────────────────────────────────────────────────────────

  function patchLocal(clientMessageId: string, patch: Partial<LocalMessage>) {
    locals.value = locals.value.map((local) =>
      local.clientMessageId === clientMessageId ? { ...local, ...patch } : local,
    );
  }

  function fail(clientMessageId: string, failure: ApiFailure) {
    patchLocal(clientMessageId, { state: 'failed', failure });
  }

  async function deliver(local: LocalMessage) {
    patchLocal(local.clientMessageId, { state: 'pending', failure: null });
    let uploadId = local.uploadId;
    if (local.kind === ChatMessageKind.PHOTO && !uploadId) {
      const blob = local.blob!;
      const created = await attempt(() =>
        createChatPhotoUpload({ contentType: CHAT_PHOTO_TYPE, sizeBytes: blob.size }),
      );
      if (isClosed(created.failure)) return close();
      if (!created.data) return fail(local.clientMessageId, created.failure);
      try {
        await putWithProgress(created.data.uploadUrl, blob, CHAT_PHOTO_TYPE, () => {});
      } catch {
        // The PUT did not get through (offline, aborted): the bubble offers a retry.
        return fail(local.clientMessageId, apiFailure(WebErrorCode.NETWORK));
      }
      uploadId = created.data.uploadId;
      patchLocal(local.clientMessageId, { uploadId });
    }
    const { data, failure } = await attempt(() =>
      sendMessage(conversationId, {
        clientMessageId: local.clientMessageId,
        ...contentInput(local, uploadId),
      }),
    );
    if (isClosed(failure)) return close();
    if (!data) return fail(local.clientMessageId, failure);
    upsert([data.message]);
    inbox.applyMessage(data.message);
  }

  /** What `sendMessage` carries besides the ids, by kind (CHA-5). */
  function contentInput(local: LocalMessage, uploadId: string | null) {
    if (local.kind === ChatMessageKind.PHOTO) return { photoUploadId: uploadId ?? undefined };
    return { text: local.text ?? undefined };
  }

  function enqueue(
    partial: Pick<LocalMessage, 'kind'> & Partial<Pick<LocalMessage, 'text' | 'blob' | 'previewUrl'>>,
  ) {
    const message: LocalMessage = {
      text: null,
      blob: null,
      previewUrl: null,
      ...partial,
      clientMessageId: newClientMessageId(),
      createdAt: new Date().toISOString(),
      state: 'pending',
      failure: null,
      uploadId: null,
    };
    locals.value = [...locals.value, message];
    void deliver(message);
  }

  /** CHA-6: 1–1000 characters after trimming; returns false when the text is not sendable. */
  function sendText(raw: string): boolean {
    const text = raw.trim();
    if (!text || text.length > MESSAGE_LIMITS.textMax || status.value !== 'ready') return false;
    stopTyping();
    enqueue({ kind: ChatMessageKind.TEXT, text });
    return true;
  }

  /** Resolves to a failure when the file is refused before anything is sent. */
  async function sendPhoto(file: File): Promise<ApiFailure | null> {
    if (status.value !== 'ready') return null;
    let blob: Blob;
    try {
      blob = await resizeChatPhoto(file);
    } catch (error) {
      if (error instanceof ChatPhotoError) return apiFailure(error.code);
      reportError(error, 'chat.resizePhoto');
      return apiFailure(ErrorCode.PHOTO_UNSUPPORTED);
    }
    enqueue({ kind: ChatMessageKind.PHOTO, blob, previewUrl: URL.createObjectURL(blob) });
    return null;
  }

  /** CHA-90: resolves to a failure when it did not work; anything but `UNSEND_EXPIRED` or a lost connection reads as `UNSEND_FAILED`. */
  async function unsend(messageId: string): Promise<ApiFailure | null> {
    const { data, failure } = await attempt(() => unsendMessage(messageId));
    if (failure) {
      if (failure.code === ErrorCode.UNSEND_EXPIRED || failure.code === WebErrorCode.NETWORK) return failure;
      // NOT_FOUND may mean the conversation is gone (CHA-29): check, and close if so.
      if (CLOSED_CODES.includes(failure.code)) void loadConversation();
      return apiFailure(WebErrorCode.UNSEND_FAILED);
    }
    if (!data) return apiFailure(WebErrorCode.UNSEND_FAILED);
    upsert([data.message]);
    inbox.applyUnsent(data.message);
    return null;
  }

  /** Same `clientMessageId`, so a send that did reach the server is not doubled (CHA-9). */
  function retry(clientMessageId: string) {
    const local = locals.value.find((item) => item.clientMessageId === clientMessageId);
    if (local?.state === 'failed') void deliver(local);
  }

  function discard(clientMessageId: string) {
    dropLocals((local) => local.clientMessageId === clientMessageId);
  }

  // ── Typing (CHA-19) ────────────────────────────────────────────────────

  let typingSentAt = 0;
  let typingOn = false;

  function typing() {
    if (status.value !== 'ready') return;
    const now = Date.now();
    if (now - typingSentAt < TYPING_THROTTLE_MS) return;
    typingSentAt = now;
    typingOn = true;
    void attempt(() => setTyping(conversationId, { isTyping: true }));
  }

  function stopTyping() {
    if (!typingOn) return;
    typingOn = false;
    typingSentAt = 0;
    void attempt(() => setTyping(conversationId, { isTyping: false }));
  }

  let typingTimer: ReturnType<typeof setTimeout> | null = null;
  function showTyping(active: boolean) {
    if (typingTimer) clearTimeout(typingTimer);
    typingTimer = null;
    otherTyping.value = active;
    if (active) typingTimer = setTimeout(() => (otherTyping.value = false), TYPING_SHOW_MS);
  }

  // CHA-19: the other member's typing state; events of every conversation arrive, so filter.
  useRealtimeEvent('typingChanged', (event) => {
    const typing = event.data;
    if (typing.conversationId === conversationId && typing.userId === conversation.value?.otherUserId) {
      showTyping(typing.isTyping);
    }
  });

  // ── Read receipts (CHA-17, CHA-18) ─────────────────────────────────────

  /** The newest message I have marked read here or on another device. */
  let markedUpTo: string | null = null;

  useRealtimeEvent('conversationRead', (event) => {
    const receipt = event.data.receipt;
    if (receipt.conversationId !== conversationId || !receipt.lastReadMessageId) return;
    if (receipt.userId === conversation.value?.otherUserId) {
      if (isAfter(receipt.lastReadMessageId, otherLastReadId.value))
        otherLastReadId.value = receipt.lastReadMessageId;
    } else {
      // Read on another of my devices.
      markedUpTo = isAfter(receipt.lastReadMessageId, markedUpTo) ? receipt.lastReadMessageId : markedUpTo;
      inbox.markedRead(conversationId);
    }
  });

  const newestFromOther = computed(() => messages.value.findLast((message) => !message.mine)?.id ?? null);

  async function markRead() {
    const target = newestFromOther.value;
    if (!target || !options.canRead.value || status.value !== 'ready' || !isAfter(target, markedUpTo)) return;
    markedUpTo = target;
    const { failure } = await attempt(() => markConversationRead(conversationId, { messageId: target }));
    if (isClosed(failure)) return close();
    if (failure) {
      markedUpTo = null;
      return;
    }
    inbox.markedRead(conversationId);
  }

  watch([newestFromOther, options.canRead, status], () => void markRead());

  // ── Live events ────────────────────────────────────────────────────────

  const offEvent = onChatEvent((event) => {
    if (event.type === 'resync') return void catchUp();
    if (event.message.conversationId !== conversationId) return;
    if (event.type === 'unsent') {
      // CHA-92: replace by id; one outside the loaded pages shows on its own when paged in.
      if (messages.value.some((message) => message.id === event.message.id)) upsert([event.message]);
      return;
    }
    if (!event.message.mine) showTyping(false);
    upsert([event.message]);
  });

  /** A signed photo URL lasts 5 minutes: the message just newer than an expired one pages back to exactly it. */
  const refreshedAt = new Map<string, number>();
  async function refreshPhoto(messageId: string) {
    // At most once per signed URL lifetime, so a URL that keeps failing does not loop.
    if (Date.now() - (refreshedAt.get(messageId) ?? 0) < SIGNED_URL_FRESH_MS) return;
    refreshedAt.set(messageId, Date.now());
    const index = messages.value.findIndex((message) => message.id === messageId);
    if (index < 0) return;
    const newer = messages.value[index + 1];
    const { data } = await fetchMessages(newer ? { before: newer.id, first: 1 } : { first: 1 });
    const fresh = data?.data?.find((message) => message.id === messageId);
    if (fresh) upsert([fresh]);
  }

  // ── What the screen shows ──────────────────────────────────────────────

  const bubbles = computed<ChatBubble[]>(() => {
    const lastRead = otherLastReadId.value;
    const server = messages.value.map<ChatBubble>((message) => ({
      key: message.clientMessageId || message.id,
      id: message.id,
      clientMessageId: message.clientMessageId,
      mine: message.mine,
      kind: message.kind,
      text: message.text ?? null,
      photoUrl: message.photoUrl ?? null,
      unsentAt: message.unsentAt ?? null,
      unsendableUntil: message.unsendableUntil ?? null,
      createdAt: message.createdAt,
      status:
        message.mine && message.status !== ChatMessageStatus.SENDING && lastRead && lastRead >= message.id
          ? ChatMessageStatus.READ
          : (message.status ?? null),
      local: null,
      failure: null,
    }));
    const pending = locals.value.map<ChatBubble>((local) => ({
      key: local.clientMessageId,
      id: null,
      clientMessageId: local.clientMessageId,
      mine: true,
      kind: local.kind,
      text: local.text,
      photoUrl: local.kind === ChatMessageKind.PHOTO ? local.previewUrl : null,
      unsentAt: null,
      unsendableUntil: null,
      createdAt: local.createdAt,
      status: ChatMessageStatus.SENDING,
      local: local.state,
      failure: local.failure,
    }));
    return [...server, ...pending];
  });

  onMounted(() => {
    inbox.activeId.value = conversationId;
    void refresh();
  });

  onBeforeUnmount(() => {
    offEvent();
    stopTyping();
    if (typingTimer) clearTimeout(typingTimer);
    if (inbox.activeId.value === conversationId) inbox.activeId.value = null;
    if (inbox.opened.value?.id === conversationId) inbox.opened.value = null;
    dropLocals(() => true);
  });

  return {
    conversation,
    status,
    bubbles,
    hasOlder,
    loadingOlder,
    loadMoreError,
    refreshError,
    otherTyping,
    refresh,
    loadMore,
    catchUp,
    sendText,
    sendPhoto,
    unsend,
    retry,
    discard,
    typing,
    stopTyping,
    refreshPhoto,
  };
}
