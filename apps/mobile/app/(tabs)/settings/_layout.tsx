import { Stack } from 'expo-router';
import { useTranslation } from 'react-i18next';
import { useStackScreenOptions } from '@/shared/hooks/use-stack-screen-options';

/** A deep link or push straight to a nested screen still gets `index` underneath for Back (ENG-344). */
export const unstable_settings = { initialRouteName: 'index' };

export default function SettingsLayout() {
  const screenOptions = useStackScreenOptions();
  const { t } = useTranslation();
  return (
    <Stack screenOptions={screenOptions}>
      <Stack.Screen name="index" options={{ title: t('settings.title') }} />
      <Stack.Screen name="notifications" options={{ title: t('notifications.settings.title') }} />
      <Stack.Screen name="email" options={{ title: t('settings.email.title') }} />
      <Stack.Screen name="phone" options={{ title: t('settings.phone.title') }} />
      <Stack.Screen name="sign-in-methods" options={{ title: t('settings.methods.title') }} />
      <Stack.Screen name="data-export" options={{ title: t('settings.dataExport.title') }} />
      <Stack.Screen name="delete-account" options={{ title: t('settings.delete.title') }} />
    </Stack>
  );
}
