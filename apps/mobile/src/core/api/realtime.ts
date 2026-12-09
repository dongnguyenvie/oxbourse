import { AppState } from 'react-native';

import { REALTIME_PROTOCOL } from '@/core/brand';
import { WS_URL } from '@/core/config';
import { sessionStore } from '@/core/session';
import { createEmitter } from '@/core/store';
import type {
  ChatConversationReadEvent,
  ChatMessageAddedEvent,
  ChatMessageUnsentEvent,
  ChatTypingChangedEvent,
} from './__generated__/models';
import { refreshSession } from './refresh';

/** Every frame of `GET /v1/realtime` (the oneOf documented on that operation): `{ type, data }`. */
export type RealtimeEvent =
  ChatConversationReadEvent | ChatMessageAddedEvent | ChatMessageUnsentEvent | ChatTypingChangedEvent;

export type RealtimeEventType = RealtimeEvent['type'];
type EventOf<T extends RealtimeEventType> = Extract<RealtimeEvent, { type: T }>;

const BACKOFF_MS = [1_000, 2_000, 4_000, 8_000, 15_000, 30_000];
/** Close codes of ENG-37 (the server sends them; `TOKEN_REFRESHED` is ours, sent to ourselves). */
const SERVER_SHUTDOWN = 1001;
const SESSION_ENDED = 4001;
const TOO_SLOW = 4008;
const TOO_MANY_SOCKETS = 4029;
/** Close code that asks the server side to drop us; we use it to swap in a refreshed token. */
const TOKEN_REFRESHED = 4205;
/** A socket open this long has passed a server ping (30 s), so its session is live. */
const STABLE_MS = 30_000;

const events = createEmitter<[event: RealtimeEvent]>();
const reconnected = createEmitter();

let socket: WebSocket | null = null;
let listeners = 0;
let attempt = 0;
let timer: ReturnType<typeof setTimeout> | null = null;
let connectedOnce = false;
let lastToken: string | null = null;
/** A connect is in progress (it may await a token refresh). */
let opening = false;
/** 4001 seen: the next connect refreshes the token first, and a second 4001 signs out. */
let refreshFirst = false;
let sessionEnded = false;
let stableTimer: ReturnType<typeof setTimeout> | null = null;
/** 4029: no reconnect until the app comes to the foreground (or the member signs in again). */
let blocked = false;

function isEvent(value: unknown): value is RealtimeEvent {
  return !!value && typeof value === 'object' && typeof (value as { type?: unknown }).type === 'string';
}

async function open() {
  timer = null;
  if (opening || blocked || listeners === 0 || sessionStore.get().status !== 'signedIn' || socket) return;
  opening = true;
  if (refreshFirst || sessionStore.needsRefresh()) {
    const refreshed = await refreshSession();
    // After a 4001 never connect with the refused token: retry the refresh with backoff.
    if (refreshFirst && !refreshed) {
      opening = false;
      return schedule();
    }
    refreshFirst = false;
  }
  opening = false;
  const { accessToken } = sessionStore.get();
  if (!accessToken || socket || listeners === 0) return schedule();
  const ws = new WebSocket(WS_URL, [REALTIME_PROTOCOL, `bearer.${accessToken}`]);
  socket = ws;
  ws.onopen = () => {
    attempt = 0;
    stableTimer = setTimeout(() => {
      stableTimer = null;
      sessionEnded = false;
    }, STABLE_MS);
    // CHA-15: events may have been missed while the socket was down; listeners refetch.
    if (connectedOnce) reconnected.emit();
    connectedOnce = true;
  };
  ws.onmessage = (message) => {
    try {
      const frame: unknown = JSON.parse(String(message.data));
      if (isEvent(frame)) events.emit(frame);
    } catch {
      // A frame that is not JSON carries nothing the app could use.
    }
  };
  ws.onclose = (event) => {
    if (socket === ws) socket = null;
    if (stableTimer) clearTimeout(stableTimer);
    stableTimer = null;
    switch (event.code) {
      case SERVER_SHUTDOWN:
        // The server is restarting: reconnect with backoff.
        break;
      case SESSION_ENDED:
        // Refresh once and reconnect with the new token; a second 4001 signs out.
        if (sessionEnded) {
          void sessionStore.clear();
          return;
        }
        sessionEnded = true;
        refreshFirst = true;
        attempt = 0;
        break;
      case TOO_SLOW:
        // We missed events: reconnect now; onopen tells the listeners to refetch.
        attempt = 0;
        break;
      case TOO_MANY_SOCKETS:
        // Another socket of this member must close first; the foreground retries.
        blocked = true;
        return;
      default:
        // Network drops and any other close reconnect with backoff.
        break;
    }
    schedule();
  };
  ws.onerror = () => {
    // The close event that follows reconnects.
  };
}

function schedule() {
  if (timer || socket || listeners === 0 || sessionStore.get().status !== 'signedIn') return;
  const delay = BACKOFF_MS[Math.min(attempt, BACKOFF_MS.length - 1)]!;
  attempt += 1;
  timer = setTimeout(() => void open(), delay);
}

function close() {
  if (timer) clearTimeout(timer);
  timer = null;
  const ws = socket;
  socket = null;
  ws?.close();
}

/**
 * Listens to the realtime socket for one event type; the socket opens with the first listener while
 * signed in and reconnects with backoff. Returns the unsubscribe function.
 */
export function onRealtime<T extends RealtimeEventType>(type: T, handler: (event: EventOf<T>) => void) {
  const off = events.on((event) => {
    if (event.type === type) handler(event as EventOf<T>);
  });
  listeners += 1;
  void open();
  return () => {
    off();
    listeners -= 1;
    if (listeners === 0) close();
  };
}

/** Called after every reconnect of the socket (not the first connect). */
export const onRealtimeReconnect = reconnected.on;

/** Foreground: retry now, also after a 4029 block. */
AppState.addEventListener('change', (next) => {
  if (next !== 'active' || listeners === 0) return;
  blocked = false;
  if (timer) clearTimeout(timer);
  timer = null;
  void open();
});

// Sign out closes the socket; a refreshed token reconnects so the server sees the new one.
sessionStore.subscribe(() => {
  const { status, accessToken } = sessionStore.get();
  if (status !== 'signedIn') {
    close();
    attempt = 0;
    connectedOnce = false;
    refreshFirst = false;
    sessionEnded = false;
    blocked = false;
  } else if (lastToken && accessToken && accessToken !== lastToken && socket?.readyState === WebSocket.OPEN) {
    socket.close(TOKEN_REFRESHED, 'Token refreshed');
  } else if (listeners > 0) {
    void open();
  }
  lastToken = accessToken;
});
