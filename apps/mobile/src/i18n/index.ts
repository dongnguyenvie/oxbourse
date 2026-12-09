import { initI18n } from '@/core/i18n';
import { en } from './en';
import { vi } from './vi';

// The app's messages, handed to the i18n engine once; `app/_layout.tsx` imports this file first (ENG-494).
initI18n({ en, vi });
