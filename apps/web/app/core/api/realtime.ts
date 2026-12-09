import { getCurrentInstance, onScopeDispose } from 'vue';
import { getAccessToken, refreshSession, signOut } from '~/core/session/session';

/**
 * The realtime client: one WebSocket to `GET /v1/realtime`, authenticated
 * with the `Sec-WebSocket-Protocol` pair `oxb.realtime.v1` + `bearer.<token>`, frames are
 * `{ type, data }` envelopes typed from the generated models. Reconnects with backoff; the token is
 * read again on each connect. Feature hooks subscribe by event `type` with `useRealtimeEvent`
 * and update the query cache or their own state.
 */

/** A frame of the stream; no event type is published yet, so `type` is any string. */
export type RealtimeEvent = { type: string; data?: unknown };
export type RealtimeEventType = RealtimeEvent['type'];
export type RealtimeEventOf<T extends RealtimeEventType> = Omit<RealtimeEvent, 'type'> & { type: T };

const PROTOCOL = 'oxb.realtime.v1';
const BACKOFF_MS = [500, 1000, 2000, 5000, 10_000, 30_000];

/** Close codes of D6 (ENG-37); any other code takes the backoff path. */
const CLOSE_SHUTTING_DOWN = 1001;
const CLOSE_SESSION_ENDED = 4001;
const CLOSE_TOO_SLOW = 4008;
const CLOSE_TOO_MANY_SOCKETS = 4029;
/**
 * A 4001 this soon after the socket opened means the new token was refused too: sign out
 * instead of refreshing again, so a rejected session cannot loop.
 */
const SESSION_STABLE_MS = 60_000;

type Listener = (event: RealtimeEvent) => void;

let wsUrl = '';
let socket: WebSocket | null = null;
let running = false;
let attempt = 0;
let retryTimer: ReturnType<typeof setTimeout> | null = null;
let lastOpenAt = 0;
/** Set when the close may have dropped events: the next open refetches. */
let refetchOnOpen = false;
const listeners = new Set<Listener>();
const reconnectListeners = new Set<() => void>();
/** Public streams (MKD-20) with the number of holders; re-sent on every open. */
const streamRefs = new Map<string, number>();

function sendOp(op: 'subscribe' | 'unsubscribe', streams: string[]) {
  if (!streams.length || !socket || socket.readyState !== WebSocket.OPEN) return;
  socket.send(JSON.stringify({ op, streams }));
}

async function connect() {
  if (!running || socket) return;
  const token = await getAccessToken();
  if (!running || socket || !token) return;
  const ws = new WebSocket(wsUrl, [PROTOCOL, `bearer.${token}`]);
  socket = ws;
  ws.onopen = () => {
    const recovered = attempt > 0 || refetchOnOpen;
    attempt = 0;
    refetchOnOpen = false;
    lastOpenAt = Date.now();
    sendOp('subscribe', [...streamRefs.keys()]);
    // Events missed while offline are not replayed: listeners refetch what they show.
    if (recovered) reconnectListeners.forEach((listener) => listener());
  };
  ws.onmessage = (message) => {
    try {
      const event = JSON.parse(String(message.data)) as RealtimeEvent;
      if (event && typeof event.type === 'string') listeners.forEach((listener) => listener(event));
    } catch {
      // A frame that is not a JSON envelope (ping text, junk) is ignored.
    }
  };
  ws.onclose = (close) => {
    if (socket === ws) socket = null;
    if (!running) return;
    switch (close.code) {
      case CLOSE_SESSION_ENDED:
        // Never a blind reconnect: refresh once or sign out.
        void recoverSession();
        return;
      case CLOSE_TOO_MANY_SOCKETS:
        // Over the per-member socket cap: stop until the member signs in again.
        halt();
        return;
      case CLOSE_TOO_SLOW:
      case CLOSE_SHUTTING_DOWN:
        refetchOnOpen = true;
        break;
      default:
        break;
    }
    scheduleReconnect();
  };
}

function scheduleReconnect() {
  const delay = BACKOFF_MS[Math.min(attempt, BACKOFF_MS.length - 1)]!;
  attempt += 1;
  retryTimer = setTimeout(() => void connect(), delay);
}

/** After a 4001: one token refresh and a reconnect, or sign out when the refresh fails. */
async function recoverSession() {
  const stable = Date.now() - lastOpenAt > SESSION_STABLE_MS;
  if (stable && (await refreshSession())) {
    attempt = 0;
    void connect();
    return;
  }
  await signOut();
}

function halt() {
  running = false;
  attempt = 0;
  refetchOnOpen = false;
  if (retryTimer) clearTimeout(retryTimer);
  retryTimer = null;
}

/** Starts the connection while signed in (the api plugin calls this). */
export function startRealtime(url: string) {
  wsUrl = url;
  running = true;
  lastOpenAt = 0;
  void connect();
}

/** Reconnects with the current token after a refresh. */
export function restartRealtime() {
  if (!running) return;
  socket?.close(1000, 'token refreshed');
}

export function stopRealtime() {
  halt();
  socket?.close(1000, 'signed out');
  socket = null;
}

/**
 * Calls `handler` for every event of `type` until the calling scope (component / effect scope)
 * is disposed. `onReconnect` runs after a dropped connection came back: refetch there.
 */
export function useRealtimeEvent<T extends RealtimeEventType>(
  type: T,
  handler: (event: RealtimeEventOf<T>) => void,
  onReconnect?: () => void,
) {
  const listener: Listener = (event) => {
    if (event.type === type) handler(event as RealtimeEventOf<T>);
  };
  listeners.add(listener);
  if (onReconnect) reconnectListeners.add(onReconnect);
  const dispose = () => {
    listeners.delete(listener);
    if (onReconnect) reconnectListeners.delete(onReconnect);
  };
  if (getCurrentInstance()) onScopeDispose(dispose);
  return dispose;
}

/**
 * Subscribes the socket to public streams (MKD-20, e.g. `depth.BTCUSDT`) until the calling scope
 * ends; a reconnect subscribes again. Returns the unsubscribe.
 */
export function subscribeStreams(streams: string[]) {
  const fresh: string[] = [];
  for (const name of streams) {
    const count = streamRefs.get(name) ?? 0;
    streamRefs.set(name, count + 1);
    if (count === 0) fresh.push(name);
  }
  sendOp('subscribe', fresh);
  let active = true;
  const dispose = () => {
    if (!active) return;
    active = false;
    const gone: string[] = [];
    for (const name of streams) {
      const count = (streamRefs.get(name) ?? 1) - 1;
      if (count <= 0) {
        streamRefs.delete(name);
        gone.push(name);
      } else {
        streamRefs.set(name, count);
      }
    }
    sendOp('unsubscribe', gone);
  };
  if (getCurrentInstance()) onScopeDispose(dispose);
  return dispose;
}

/**
 * Subscribes the socket to a public stream (MKD-20, e.g. `candles.BTCUSDT.1m`) and calls
 * `handler` with each frame's `data` until the returned function (or the calling scope) disposes
 * it. Subscriptions are counted per stream and sent again after every reconnect; `onReconnect`
 * runs after a dropped connection came back, to refetch what the stream missed (XUI-8).
 */
export function useRealtimeStream<T = unknown>(
  stream: string,
  handler: (data: T) => void,
  onReconnect?: () => void,
) {
  const stopEvent = useRealtimeEvent(stream, (event) => handler(event.data as T), onReconnect);
  const refs = streamRefs.get(stream) ?? 0;
  streamRefs.set(stream, refs + 1);
  if (refs === 0) sendOp('subscribe', [stream]);
  let done = false;
  const dispose = () => {
    if (done) return;
    done = true;
    stopEvent();
    const left = (streamRefs.get(stream) ?? 1) - 1;
    if (left > 0) {
      streamRefs.set(stream, left);
      return;
    }
    streamRefs.delete(stream);
    sendOp('unsubscribe', [stream]);
  };
  if (getCurrentInstance()) onScopeDispose(dispose);
  return dispose;
}
