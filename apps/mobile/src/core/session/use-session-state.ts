import { sessionStore } from './session-store';

/** Session state without the API client; for code outside the API provider. */
export function useSessionState() {
  return sessionStore.use();
}
