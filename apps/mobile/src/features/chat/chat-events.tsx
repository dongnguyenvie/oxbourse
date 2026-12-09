import { useEffect } from 'react';
import { AppState } from 'react-native';
import { onRealtimeReconnect, useRealtimeEvent } from '@/core/api';
import { createEmitter } from '@/core/store';
import { applyMessage, applyUnsent, loadUnread, useConversations } from './conversations-store';
import type { ChatMessage } from './types';

type Listener = {
  message: (message: ChatMessage) => void;
  unsent: (message: ChatMessage) => void;
  resync: () => void;
};
type ChatEvent = { type: 'message' | 'unsent'; message: ChatMessage } | { type: 'resync' };
const events = createEmitter<[event: ChatEvent]>();

/** The open chat screen hears new messages and resync requests from the one socket subscription. */
export function onChatEvents(listener: Listener) {
  return events.on((event) =>
    event.type === 'resync' ? listener.resync() : listener[event.type](event.message),
  );
}

/**
 * Realtime for chats while signed in (CHA-13, CHA-15): the `messageAdded` event for all
 * conversations feeds the list, the badge and the open chat; a socket reconnect or the app coming to the foreground refetches.
 * Mounted once under the tabs; renders nothing.
 */
export function ChatEvents() {
  const { refresh } = useConversations();

  useRealtimeEvent('messageAdded', ({ data }) => {
    const { message } = data;
    // First message of a conversation: not listed yet, so the list and the badge come from the API.
    if (!applyMessage(message)) {
      void refresh(true);
      void loadUnread();
    }
    events.emit({ type: 'message', message });
  });
  // CHA-92: the placeholder replaces the bubble and, as the last message, the preview. An unread one stops counting (CHA-91).
  useRealtimeEvent('messageUnsent', ({ data }) => {
    const { message } = data;
    if (applyUnsent(message)) {
      void refresh(true);
      void loadUnread();
    }
    events.emit({ type: 'unsent', message });
  });

  useEffect(() => {
    const resync = () => {
      void refresh(true);
      void loadUnread();
      events.emit({ type: 'resync' });
    };
    resync();
    const off = onRealtimeReconnect(resync);
    const sub = AppState.addEventListener('change', (next) => {
      if (next === 'active') resync();
    });
    return () => {
      off();
      sub.remove();
    };
  }, [refresh]);

  return null;
}
