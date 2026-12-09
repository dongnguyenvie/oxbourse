import { getCurrentScope, onScopeDispose } from 'vue';

/**
 * Events one feature raises and another reacts to, so the feature graph stays
 * one-way (ENG-459): the feature that owns an event declares it by augmenting
 * `AppEvents` next to its types; any feature emits or listens without importing
 * the owner. Client-side handles at module scope only (ENG-410), like
 * `features/chat/chat-events.ts`.
 */
// eslint-disable-next-line @typescript-eslint/no-empty-object-type
export interface AppEvents {}

export type AppEventName = keyof AppEvents;

const handlers = new Map<AppEventName, Set<(payload: never) => void>>();

export function emitAppEvent<K extends AppEventName>(name: K, payload: AppEvents[K]) {
  for (const handler of handlers.get(name) ?? []) (handler as (payload: AppEvents[K]) => void)(payload);
}

/** Subscribes until the calling component or effect scope ends; returns the unsubscribe. */
export function onAppEvent<K extends AppEventName>(name: K, handler: (payload: AppEvents[K]) => void) {
  const set = handlers.get(name) ?? new Set();
  handlers.set(name, set);
  set.add(handler as (payload: never) => void);
  const off = () => set.delete(handler as (payload: never) => void);
  if (getCurrentScope()) onScopeDispose(off);
  return off;
}
