import { DEFAULT_LOCALE, Locale } from '@repo/core';
import AsyncStorage from '@react-native-async-storage/async-storage';
import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';
import { storageKey } from '@/core/brand';

const STORAGE_KEY = storageKey('locale');

/** Starts i18next with one message tree per locale; the app calls it once, from `src/i18n` (ENG-494). */
export function initI18n(messages: Record<Locale, object>) {
  // Default is always EN; expo-localization is only used when the user has not chosen yet.
  i18n.use(initReactI18next).init({
    resources: Object.fromEntries(
      Object.entries(messages).map(([locale, translation]) => [locale, { translation }]),
    ),
    lng: DEFAULT_LOCALE,
    fallbackLng: DEFAULT_LOCALE,
    interpolation: { escapeValue: false },
    compatibilityJSON: 'v4',
  });
}

/** Restores the persisted locale choice; call once at app start. */
export async function restoreLocale() {
  const saved = await AsyncStorage.getItem(STORAGE_KEY);
  if (saved && (Object.values(Locale) as string[]).includes(saved)) await i18n.changeLanguage(saved);
}

export async function setLocale(locale: Locale) {
  await i18n.changeLanguage(locale);
  await AsyncStorage.setItem(STORAGE_KEY, locale);
}
