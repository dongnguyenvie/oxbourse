import type { Resources } from './en';
import { vi as shell } from './shell/vi';
import { vi as auth } from '@/features/auth/i18n/vi';
import { vi as onboarding } from '@/features/onboarding/i18n/vi';
import { vi as photos } from '@/features/photos/i18n/vi';
import { vi as chat } from '@/features/chat/i18n/vi';
import { vi as subscriptions } from '@/features/subscriptions/i18n/vi';
import { vi as notifications } from '@/features/notifications/i18n/vi';
import { vi as settings } from '@/features/settings/i18n/vi';
import { vi as appStatus } from '@/features/app-status/i18n/vi';
import { vi as legal } from '@/features/legal/i18n/vi';
import { vi as support } from '@/features/support/i18n/vi';
import { vi as safety } from '@/features/safety/i18n/vi';
import { vi as home } from '@/features/home/i18n/vi';
import { vi as members } from '@/features/members/i18n/vi';

/** Every VI message, in the shape of `en` (ENG-493). */
export const vi: Resources = {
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
