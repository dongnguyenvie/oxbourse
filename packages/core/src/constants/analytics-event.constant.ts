/** Analytics event names (ENG-13): snake_case, shared by api and web so they can't drift. */
export const AnalyticsEvent = {
  // Client events
  APP_OPENED: 'app_opened',
  SIGN_IN_STARTED: 'sign_in_started',
  ONBOARDING_STEP_VIEWED: 'onboarding_step_viewed',
  PUSH_PERMISSION_RESULT: 'push_permission_result',
  SUPPORT_SUBMITTED: 'support_submitted',
  // Server events (ENG-9): sent by the api from domain events, never by clients
  SIGNED_UP: 'signed_up',
  ONBOARDING_COMPLETED: 'onboarding_completed',
  ACCOUNT_DELETED: 'account_deleted',
} as const;

export type AnalyticsEventName = (typeof AnalyticsEvent)[keyof typeof AnalyticsEvent];

/** Properties each client event may carry; never free text, email or names (ENG-10). */
export interface AnalyticsEventProperties {
  [AnalyticsEvent.APP_OPENED]: Record<string, never>;
  [AnalyticsEvent.SIGN_IN_STARTED]: { method: 'email' | 'google' | 'password' };
  [AnalyticsEvent.ONBOARDING_STEP_VIEWED]: { step: string };
  [AnalyticsEvent.PUSH_PERMISSION_RESULT]: { result: 'granted' | 'denied' | 'skipped' };
  [AnalyticsEvent.SUPPORT_SUBMITTED]: { category: string };
  [AnalyticsEvent.SIGNED_UP]: { method: 'email' | 'google' | 'password' };
  [AnalyticsEvent.ONBOARDING_COMPLETED]: { seconds_since_sign_up: number };
  [AnalyticsEvent.ACCOUNT_DELETED]: Record<string, never>;
}
