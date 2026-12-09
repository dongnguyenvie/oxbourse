import type { Href } from 'expo-router';
import { createStore } from '@/core/store';

/** NTF-17: a link opened before the member reaches the tabs waits here until they do. */
const store = createStore<{ route: Href | null }>({ route: null });

export function setPendingLink(route: Href | null) {
  store.set({ route });
}

/** The waiting route, cleared as it is read. */
export function takePendingLink(): Href | null {
  const { route } = store.get();
  if (route) store.set({ route: null });
  return route;
}

export function usePendingLink(): Href | null {
  return store.use().route;
}
