import { en as shell } from './shell/en';
import { en as auth } from '@/features/auth/i18n/en';
import { en as onboarding } from '@/features/onboarding/i18n/en';
import { en as photos } from '@/features/photos/i18n/en';
import { en as chat } from '@/features/chat/i18n/en';
import { en as subscriptions } from '@/features/subscriptions/i18n/en';
import { en as notifications } from '@/features/notifications/i18n/en';
import { en as settings } from '@/features/settings/i18n/en';
import { en as appStatus } from '@/features/app-status/i18n/en';
import { en as legal } from '@/features/legal/i18n/en';
import { en as support } from '@/features/support/i18n/en';
import { en as safety } from '@/features/safety/i18n/en';
import { en as home } from '@/features/home/i18n/en';
import { en as members } from '@/features/members/i18n/en';

/**
 * Every EN message: the app-shell namespaces (`common`, `tabs`, `errors`) plus one namespace per
 * feature, named after its folder in camelCase and written in `src/features/<feature>/i18n/` (ENG-111, ENG-493).
 */
export const en = {
  ...shell,
  auth,
  onboarding,
  photos,
  chat,
  subscriptions,
  notifications,
  settings,
  appStatus,
  legal,
  support,
  safety,
  home,
  members,
};

export type Resources = typeof en;
