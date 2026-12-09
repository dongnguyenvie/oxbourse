import { useSyncExternalStore } from 'react';

export type Store<T extends object> = {
  get: () => T;
  /** Merges `patch` into the state and tells every subscriber. */
  set: (patch: Partial<T>) => void;
  /** Swaps the whole state (a reset to the initial value). */
  replace: (next: T) => void;
  subscribe: (listener: () => void) => () => void;
  /** The state in a component, re-rendered on every change. */
  use: () => T;
};

/**
 * The one module-level store shape (ENG-345): a feature keeps its state in `createStore(initial)`
 * and exports its own actions and `useX()` on top, never a hand-rolled listener set.
 */
export function createStore<T extends object>(initial: T): Store<T> {
  let state = initial;
  const listeners = new Set<() => void>();
  const notify = () => listeners.forEach((listener) => listener());
  const get = () => state;
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };
  return {
    get,
    set(patch) {
      state = { ...state, ...patch };
      notify();
    },
    replace(next) {
      state = next;
      notify();
    },
    subscribe,
    use: () => useSyncExternalStore(subscribe, get, get),
  };
}

export type Emitter<A extends unknown[]> = {
  emit: (...args: A) => void;
  /** Returns the unsubscribe. */
  on: (listener: (...args: A) => void) => () => void;
};

/** An event without state (a member blocked, a socket reconnected): the same listener set as `createStore`. */
export function createEmitter<A extends unknown[] = []>(): Emitter<A> {
  const listeners = new Set<(...args: A) => void>();
  return {
    emit: (...args) => listeners.forEach((listener) => listener(...args)),
    on(listener) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}
