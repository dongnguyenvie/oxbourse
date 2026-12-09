import type { ChatMessageItem } from './chat-types';

export type ChatEvent =
  | { type: 'message'; message: ChatMessageItem }
  | { type: 'unsent'; message: ChatMessageItem }
  | { type: 'resync' };

/** The open conversation screens, told about every live message and every reconnect. */
const listeners = new Set<(event: ChatEvent) => void>();

/** Subscribes a conversation screen to chat events; returns the unsubscribe. */
export function onChatEvent(listener: (event: ChatEvent) => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function emitChatEvent(event: ChatEvent) {
  for (const listener of listeners) listener(event);
}
