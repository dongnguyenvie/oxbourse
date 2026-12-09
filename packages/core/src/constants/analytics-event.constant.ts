import type { PaywallEntry } from './subscription.constant';

/** Analytics event names (ENG-13): snake_case, shared by api, web and mobile so they can't drift. */
export const AnalyticsEvent = {
  // Client events
  APP_OPENED: 'app_opened',
  SIGN_IN_STARTED: 'sign_in_started',
  ONBOARDING_STEP_VIEWED: 'onboarding_step_viewed',
  PUSH_PERMISSION_RESULT: 'push_permission_result',
  PAYWALL_VIEWED: 'paywall_viewed',
  PURCHASE_STARTED: 'purchase_started',
  PURCHASE_FAILED: 'purchase_failed',
  UPSELL_VIEWED: 'upsell_viewed',
  SUPPORT_SUBMITTED: 'support_submitted',
  // Server events (ENG-9): sent by the api from domain events, never by clients
  SIGNED_UP: 'signed_up',
  ONBOARDING_COMPLETED: 'onboarding_completed',
  FIRST_MESSAGE_SENT: 'first_message_sent',
  SUBSCRIPTION_STARTED: 'subscription_started',
  SUBSCRIPTION_ENDED: 'subscription_ended',
  ACCOUNT_DELETED: 'account_deleted',
} as const;

export type AnalyticsEventName = (typeof AnalyticsEvent)[keyof typeof AnalyticsEvent];

/** Properties each client event may carry; never free text, email or names (ENG-10). */
export interface AnalyticsEventProperties {
  [AnalyticsEvent.APP_OPENED]: Record<string, never>;
  [AnalyticsEvent.SIGN_IN_STARTED]: { method: 'email' | 'phone' | 'google' | 'apple' | 'facebook' };
  [AnalyticsEvent.ONBOARDING_STEP_VIEWED]: { step: string };
  [AnalyticsEvent.PUSH_PERMISSION_RESULT]: { result: 'granted' | 'denied' | 'skipped' };
  [AnalyticsEvent.PAYWALL_VIEWED]: { entry_point: PaywallEntry };
  [AnalyticsEvent.PURCHASE_STARTED]: { product_id: string };
  [AnalyticsEvent.PURCHASE_FAILED]: { product_id: string; reason: string };
  [AnalyticsEvent.UPSELL_VIEWED]: { entry_point: PaywallEntry };
  [AnalyticsEvent.SUPPORT_SUBMITTED]: { category: string };
  [AnalyticsEvent.SIGNED_UP]: { method: 'email' | 'phone' | 'google' | 'apple' | 'facebook' };
  [AnalyticsEvent.ONBOARDING_COMPLETED]: { seconds_since_sign_up: number };
  [AnalyticsEvent.FIRST_MESSAGE_SENT]: { type: 'text' | 'photo' };
  [AnalyticsEvent.SUBSCRIPTION_STARTED]: { plan: string; store: string; product_id: string };
  [AnalyticsEvent.SUBSCRIPTION_ENDED]: { plan: string; store: string; product_id: string };
  [AnalyticsEvent.ACCOUNT_DELETED]: Record<string, never>;
}
