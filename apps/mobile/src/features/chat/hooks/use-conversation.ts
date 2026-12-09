import * as Crypto from 'expo-crypto';
import { useIsFocused } from 'expo-router';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AppState } from 'react-native';
import { MessageKind, MessageStatus } from '@repo/core';
import {
  attempt,
  fail,
  fireAndForget,
  ok,
  readApiError,
  useRealtimeEvent,
  type ApiError,
  type ChatMessageKind,
  type Result,
} from '@/core/api';
import { IMAGE_CONTENT_TYPE, type LocalImage } from '@/shared/utils/image';
import { putMedia } from '@/core/upload';
import {
  createChatPhotoUpload,
  markConversationRead,
  messages as fetchMessages,
  sendMessage,
  setConversationViewing,
  setTyping,
  unsendMessage,
  useConversation as useConversationQuery,
} from '@/core/api/__generated__/chats/chats';
import { onChatEvents } from '../chat-events';
import {
  applyMessage,
  applyUnsent,
  findConversation,
  markReadLocally,
  onConversationClosed,
  setActiveConversation,
} from '../conversations-store';
import type { ChatMessage } from '../types';
import { prepareChatPhoto } from '../photo';

/** CHA-23: messages per page. */
const PAGE_SIZE = 50;
/** CHA-19: at most one `setTyping(true)` per 3 s. */
const TYPING_THROTTLE_MS = 3000;
/** The server expires typing after 5 s without a refresh and sends nothing; the indicator follows. */
const TYPING_SHOW_MS = 6000;
/** Catch-up pages after a reconnect before giving up and reloading (CHA-15). */
const CATCH_UP_PAGES = 5;
/** NTF-2: the server forgets an open conversation after this long without a refresh. */
const VIEWING_REFRESH_MS = 30_000;

/** A send not yet acknowledged by the API (optimistic bubble). */
type Pending = {
  clientMessageId: string;
  kind: ChatMessageKind;
  text: string | null;
  image: LocalImage | null;
  /** Kept once the photo is uploaded, so a retry only resends the message. */
  uploadId: string | null;
  /** 0–1 of the photo PUT while it uploads; null otherwise. */
  progress: number | null;
  createdAt: string;
  failed: boolean;
};

type BubbleState = 'pending' | 'failed' | 'sending' | 'sent' | 'read' | null;

/** One bubble: a server message or a pending send. `key` stays the same when a pending send lands. */
export type ChatItem = {
  key: string;
  id: string | null;
  mine: boolean;
  kind: ChatMessageKind;
  text: string | null;
  photoUrl: string | null;
  /** CHA-7: 0–1 while my photo uploads; null otherwise. */
  uploadProgress: number | null;
  /** CHA-91: shown as the "Message unsent" placeholder on both sides. */
  unsent: boolean;
  /** CHA-94: own messages only; Unsend is offered while now is before it. */
  unsendableUntil: string | null;
  createdAt: string;
  state: BubbleState;
};

function fromMessage(m: ChatMessage): ChatItem {
  return {
    key: m.mine ? m.clientMessageId : m.id,
    id: m.id,
    mine: m.mine,
    kind: m.kind,
    text: m.text ?? null,
    photoUrl: m.photoUrl ?? null,
    uploadProgress: null,
    unsent: !!m.unsentAt,
    unsendableUntil: m.unsendableUntil ?? null,
    createdAt: m.createdAt,
    state:
      m.status === MessageStatus.SENDING
        ? 'sending'
        : m.status === MessageStatus.READ
          ? 'read'
          : m.status === MessageStatus.SENT
            ? 'sent'
            : null,
  };
}

function fromPending(p: Pending): ChatItem {
  return {
    key: p.clientMessageId,
    id: null,
    mine: true,
    kind: p.kind,
    text: p.text,
    photoUrl: p.image?.uri ?? null,
    uploadProgress: p.progress,
    unsent: false,
    unsendableUntil: null,
    createdAt: p.createdAt,
    state: p.failed ? 'failed' : 'pending',
  };
}

/** Newest first; ids are UUIDv7, so they sort by time. */
function mergeMessages(current: ChatMessage[], incoming: ChatMessage[]): ChatMessage[] {
  const byId = new Map(current.map((m) => [m.id, m]));
  incoming.forEach((m) => byId.set(m.id, m));
  return [...byId.values()].sort((a, b) => (a.id < b.id ? 1 : a.id > b.id ? -1 : 0));
}

/**
 * One conversation (CHA-5..19): history with paging, realtime messages, optimistic
 * sends with retry, photo upload, typing both ways and read receipts. `closed` turns
 * true when the conversation is unreachable (CHA-29); the screen leaves without a reason.
 * A send, a retry and an unsend resolve a `Result` (ENG-368); `NOT_FOUND` is the closed
 * conversation, which `closed` already reports.
 */
export function useConversation(conversationId: string) {
  const focused = useIsFocused();
  const listed = findConversation(conversationId);
  const fetched = useConversationQuery(conversationId);
  const conversation = fetched.data?.conversation ?? listed;
  const otherUserId = conversation?.otherUserId;

  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [pending, setPending] = useState<Pending[]>([]);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [hasOlder, setHasOlder] = useState(false);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const [closed, setClosed] = useState(false);
  const [otherTyping, setOtherTyping] = useState(false);
  const [otherReadId, setOtherReadId] = useState<string | null>(null);
  const [appActive, setAppActive] = useState(AppState.currentState === 'active');

  const messagesRef = useRef(messages);
  messagesRef.current = messages;
  const typingTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const typingSentAt = useRef(0);
  const lastMarked = useRef<string | null>(null);

  const closedCodes = (code: string) => {
    if (code !== 'NOT_FOUND') return false;
    setClosed(true);
    return true;
  };

  const receive = useCallback((incoming: ChatMessage[]) => {
    if (incoming.length === 0) return;
    setMessages((current) => mergeMessages(current, incoming));
    const landed = new Set(incoming.filter((m) => m.mine).map((m) => m.clientMessageId));
    if (landed.size) setPending((current) => current.filter((p) => !landed.has(p.clientMessageId)));
  }, []);

  useEffect(() => {
    if (fetched.error) closedCodes(readApiError(fetched.error).code);
  }, [fetched.error]);

  useEffect(() => {
    const read = conversation?.otherLastReadMessageId;
    if (read) setOtherReadId((current) => (current && current >= read ? current : read));
  }, [conversation?.otherLastReadMessageId]);

  const loadLatest = useCallback(async () => {
    const result = await attempt(() => fetchMessages(conversationId, { first: PAGE_SIZE }));
    if (!result.ok) {
      if (!closedCodes(result.error.code)) setStatus((s) => (s === 'ready' ? s : 'error'));
      return;
    }
    receive(result.value.data ?? []);
    setHasOlder(result.value.pageInfo.hasNextPage);
    setStatus('ready');
  }, [conversationId, receive]);

  useEffect(() => {
    void loadLatest();
  }, [loadLatest]);

  const loadOlder = useCallback(async () => {
    const oldest = messagesRef.current[messagesRef.current.length - 1];
    if (!hasOlder || loadingOlder || !oldest) return;
    setLoadingOlder(true);
    const result = await attempt(() =>
      fetchMessages(conversationId, { first: PAGE_SIZE, before: oldest.id }),
    );
    setLoadingOlder(false);
    if (!result.ok) return void closedCodes(result.error.code);
    receive(result.value.data ?? []);
    setHasOlder(result.value.pageInfo.hasNextPage);
  }, [conversationId, hasOlder, loadingOlder, receive]);

  /** CHA-15: after a reconnect or the app returning, fetch what came after the newest known message. */
  const catchUp = useCallback(async () => {
    let after = messagesRef.current[0]?.id;
    if (!after) return loadLatest();
    for (let page = 0; page < CATCH_UP_PAGES; page++) {
      const cursor = after;
      const result = await attempt(() => fetchMessages(conversationId, { first: PAGE_SIZE, after: cursor }));
      if (!result.ok) return void closedCodes(result.error.code);
      const page = result.value.data ?? [];
      receive(page);
      if (!result.value.pageInfo.hasPreviousPage || !page[0]) return;
      after = page[0].id;
    }
    // Far behind: start over from the newest page.
    setMessages([]);
    void loadLatest();
  }, [conversationId, loadLatest, receive]);

  useEffect(
    () =>
      onChatEvents({
        message: (message) => {
          if (message.conversationId !== conversationId) return;
          receive([message]);
          if (!message.mine) setOtherTyping(false);
        },
        // CHA-92: the placeholder replaces the bubble by id.
        unsent: (message) => {
          if (message.conversationId === conversationId) receive([message]);
        },
        resync: () => void catchUp(),
      }),
    [conversationId, receive, catchUp],
  );

  useEffect(
    () =>
      onConversationClosed((closedId) => {
        if (closedId === conversationId) setClosed(true);
      }),
    [conversationId],
  );

  // While the app is in front the server counts the conversation as viewed and skips its push (CHA-16, NTF-2).
  useEffect(() => {
    if (closed || !otherUserId || !appActive) return;
    const mark = (viewing: boolean) =>
      fireAndForget(
        setConversationViewing(conversationId, { viewing }),
        'viewing flag: the next refresh sets it, and the server expires it',
      );
    mark(true);
    const id = setInterval(() => mark(true), VIEWING_REFRESH_MS);
    return () => {
      clearInterval(id);
      mark(false);
    };
  }, [closed, otherUserId, appActive, conversationId]);

  useRealtimeEvent(
    'typingChanged',
    ({ data }) => {
      if (data.conversationId === conversationId && data.userId === otherUserId) {
        if (typingTimer.current) clearTimeout(typingTimer.current);
        setOtherTyping(data.isTyping);
        if (data.isTyping) typingTimer.current = setTimeout(() => setOtherTyping(false), TYPING_SHOW_MS);
      }
    },
    closed || !otherUserId || !appActive,
  );

  useRealtimeEvent(
    'conversationRead',
    ({ data }) => {
      const read = data.receipt.lastReadMessageId;
      if (data.receipt.conversationId === conversationId && data.receipt.userId === otherUserId && read)
        setOtherReadId((current) => (current && current >= read ? current : read));
    },
    closed || !otherUserId,
  );

  useEffect(() => {
    const sub = AppState.addEventListener('change', (next) => setAppActive(next === 'active'));
    return () => {
      sub.remove();
      if (typingTimer.current) clearTimeout(typingTimer.current);
    };
  }, []);

  // Incoming messages on screen never count as unread (CHA-18).
  useEffect(() => {
    if (!focused) return;
    setActiveConversation(conversationId);
    return () => setActiveConversation(null);
  }, [focused, conversationId]);

  // CHA-17, CHA-18: read up to the newest incoming message while the screen is focused.
  const newestIncoming = useMemo(() => messages.find((m) => !m.mine)?.id ?? null, [messages]);
  useEffect(() => {
    if (!focused || !appActive || closed || !newestIncoming) return;
    if (lastMarked.current && lastMarked.current >= newestIncoming) return;
    lastMarked.current = newestIncoming;
    markReadLocally(conversationId);
    void attempt(() => markConversationRead(conversationId, { messageId: newestIncoming })).then((result) => {
      if (!result.ok && !closedCodes(result.error.code)) lastMarked.current = null;
    });
  }, [focused, appActive, closed, newestIncoming, conversationId]);

  const sendTyping = useCallback(
    (isTyping: boolean) => {
      if (closed) return;
      fireAndForget(
        setTyping(conversationId, { isTyping }),
        'typing indicator: the next keystroke sends it again',
      );
    },
    [conversationId, closed],
  );

  /** Composer text changed: `setTyping(true)` at most every 3 s, `false` once it is cleared (CHA-19). */
  const notifyTyping = useCallback(
    (text: string) => {
      const now = Date.now();
      if (text.trim()) {
        if (now - typingSentAt.current < TYPING_THROTTLE_MS) return;
        typingSentAt.current = now;
        sendTyping(true);
      } else if (typingSentAt.current) {
        typingSentAt.current = 0;
        sendTyping(false);
      }
    },
    [sendTyping],
  );

  const stopTypingRef = useRef(() => {});
  stopTypingRef.current = () => notifyTyping('');
  useEffect(() => () => stopTypingRef.current(), []);

  const patchPending = (clientMessageId: string, patch: Partial<Pending>) =>
    setPending((current) =>
      current.map((p) => (p.clientMessageId === clientMessageId ? { ...p, ...patch } : p)),
    );

  const deliver = useCallback(
    async (p: Pending): Promise<Result> => {
      patchPending(p.clientMessageId, { failed: false });
      const failed = (error: ApiError) => {
        if (!closedCodes(error.code)) patchPending(p.clientMessageId, { failed: true, progress: null });
        return fail(error);
      };
      try {
        let uploadId = p.uploadId;
        if (p.kind === MessageKind.PHOTO && !uploadId && p.image) {
          const prepared = await prepareChatPhoto(p.image);
          patchPending(p.clientMessageId, { progress: 0 });
          let shown = 0;
          const put = await putMedia({
            file: { uri: prepared.uri, contentType: IMAGE_CONTENT_TYPE },
            create: (sizeBytes) =>
              attempt(() => createChatPhotoUpload({ contentType: IMAGE_CONTENT_TYPE, sizeBytes })),
            onProgress: (progress) => {
              // A re-render per 5 %, not per progress event.
              if (progress - shown < 0.05 && progress < 1) return;
              shown = progress;
              patchPending(p.clientMessageId, { progress });
            },
          });
          if (!put.ok) return failed(put.error);
          uploadId = put.value.uploadId;
          patchPending(p.clientMessageId, { uploadId, progress: null });
        }
        const sent = await attempt(() =>
          sendMessage(conversationId, {
            clientMessageId: p.clientMessageId,
            text: p.text ?? undefined,
            photoUploadId: p.kind === MessageKind.PHOTO ? (uploadId ?? undefined) : undefined,
          }),
        );
        if (!sent.ok) return failed(sent.error);
        receive([sent.value.message]);
        applyMessage(sent.value.message);
        return ok();
      } catch (error) {
        return failed(readApiError(error));
      }
    },
    [conversationId, receive],
  );

  const enqueue = (p: Pick<Pending, 'kind'> & Partial<Pick<Pending, 'text' | 'image'>>): Promise<Result> => {
    const item: Pending = {
      text: null,
      image: null,
      ...p,
      clientMessageId: Crypto.randomUUID(),
      createdAt: new Date().toISOString(),
      failed: false,
      uploadId: null,
      progress: null,
    };
    setPending((current) => [item, ...current]);
    return deliver(item);
  };

  /** CHA-6: the caller trims and keeps it to 1–1000 characters. */
  const sendText = (text: string) => {
    notifyTyping('');
    return enqueue({ kind: MessageKind.TEXT, text });
  };

  const sendPhoto = (image: LocalImage) => enqueue({ kind: MessageKind.PHOTO, image });

  /** CHA-90: unsend my message; the placeholder replaces it here and in the list preview. */
  const unsend = async (messageId: string): Promise<Result> => {
    const result = await attempt(() => unsendMessage(messageId));
    if (result.ok) {
      receive([result.value.message]);
      applyUnsent(result.value.message);
      return ok();
    }
    const { code } = result.error;
    if (closedCodes(code)) return fail({ code });
    return fail({ code: code === 'UNSEND_EXPIRED' ? code : 'UNSEND_FAILED' });
  };

  const retry = (key: string): Promise<Result> => {
    const p = pending.find((x) => x.clientMessageId === key);
    return p?.failed ? deliver(p) : Promise.resolve(ok());
  };

  const items = useMemo(
    () => [...pending.map(fromPending), ...messages.map(fromMessage)],
    [pending, messages],
  );

  /** "Seen" sits under my newest sent message once the other member read it. */
  const seenKey = useMemo(() => {
    if (pending.length) return null;
    const mine = messages.find((m) => m.mine && m.status !== MessageStatus.SENDING);
    if (!mine) return null;
    const read = mine.status === MessageStatus.READ || (otherReadId != null && otherReadId >= mine.id);
    return read ? fromMessage(mine).key : null;
  }, [messages, pending.length, otherReadId]);

  return {
    conversation,
    status,
    items,
    hasOlder,
    loadingOlder,
    loadOlder,
    reload: loadLatest,
    closed,
    otherTyping,
    seenKey,
    notifyTyping,
    sendText,
    sendPhoto,
    unsend,
    retry,
  };
}
