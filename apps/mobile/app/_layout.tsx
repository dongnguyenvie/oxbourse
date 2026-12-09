import '../global.css';
import '@/i18n';

import { PortalHost } from '@rn-primitives/portal';
import { Fraunces_600SemiBold, Fraunces_700Bold, Fraunces_700Bold_Italic } from '@expo-google-fonts/fraunces';
import {
  PlusJakartaSans_400Regular,
  PlusJakartaSans_500Medium,
  PlusJakartaSans_600SemiBold,
  PlusJakartaSans_700Bold,
  PlusJakartaSans_800ExtraBold,
} from '@expo-google-fonts/plus-jakarta-sans';
import { useFonts } from 'expo-font';
import { DarkTheme, DefaultTheme, Stack, ThemeProvider } from 'expo-router';
import * as SplashScreen from 'expo-splash-screen';
import { StatusBar } from 'expo-status-bar';
import { useEffect } from 'react';
import { useColorScheme } from 'react-native';
import { GestureHandlerRootView } from 'react-native-gesture-handler';
import { KeyboardProvider } from 'react-native-keyboard-controller';
import { SafeAreaProvider } from 'react-native-safe-area-context';
import { DialogProvider } from '@/shared/components/confirm-dialog';
import { ToastProvider } from '@/shared/components/toast';
import { AppStatusGate } from '@/features/app-status';
import { useAuthRoute } from '@/features/auth';
import { restoreLocale } from '@/core/i18n';
import { PushSetup } from '@/features/notifications';
import { ModerationNotice } from '@/features/safety';
import { PurchaseSync } from '@/features/subscriptions';
import { sessionStore } from '@/core/session';
import { ApiProvider, refreshSession } from '@/core/api';
import { ignoreError, initSentry, useObservability, wrapWithSentry } from '@/core/observability';
import { SCHEMES } from '@/shared/theme/colors';

initSentry();
// Keep the splash up until the brand fonts are ready.
SplashScreen.preventAutoHideAsync().catch(ignoreError('splash already hidden'));

/** Signed-out, consent, onboarding and tabs groups; a guard flip sends the member to `index`, which redirects. */
function RootStack() {
  const route = useAuthRoute();

  // Cold start while signed in: refresh now so status / needsConsent come from the API (ACC-92).
  useEffect(() => {
    const { status, accessToken } = sessionStore.get();
    if (status === 'signedIn' && !accessToken) refreshSession();
  }, [route === 'loading']);

  if (route === 'loading') return null;
  return (
    <>
      {route === 'tabs' ? <PurchaseSync /> : null}
      {route === 'tabs' ? <ModerationNotice /> : null}
      <Stack screenOptions={{ headerShown: false }}>
        <Stack.Screen name="index" />
        <Stack.Screen name="legal" />
        <Stack.Screen name="support" />
        <Stack.Protected guard={route === 'auth' || route === 'consent'}>
          <Stack.Screen name="(auth)" />
        </Stack.Protected>
        <Stack.Protected guard={route === 'onboarding'}>
          <Stack.Screen name="(onboarding)" />
        </Stack.Protected>
        <Stack.Protected guard={route === 'tabs'}>
          <Stack.Screen name="(tabs)" />
          <Stack.Screen name="chat/[conversationId]" />
          <Stack.Screen name="paywall" options={{ presentation: 'modal' }} />
        </Stack.Protected>
      </Stack>
    </>
  );
}

const NAV_THEMES = {
  light: {
    ...DefaultTheme,
    colors: {
      ...DefaultTheme.colors,
      primary: SCHEMES.light.primary,
      background: SCHEMES.light.canvas,
      card: SCHEMES.light.canvas,
      text: SCHEMES.light.ink,
      border: SCHEMES.light.line,
    },
  },
  dark: {
    ...DarkTheme,
    colors: {
      ...DarkTheme.colors,
      primary: SCHEMES.dark.primary,
      background: SCHEMES.dark.canvas,
      card: SCHEMES.dark.canvas,
      text: SCHEMES.dark.ink,
      border: SCHEMES.dark.line,
    },
  },
};

function RootLayout() {
  const scheme = useColorScheme() === 'dark' ? 'dark' : 'light';
  useObservability();
  const [fontsLoaded, fontError] = useFonts({
    PlusJakartaSans_400Regular,
    PlusJakartaSans_500Medium,
    PlusJakartaSans_600SemiBold,
    PlusJakartaSans_700Bold,
    PlusJakartaSans_800ExtraBold,
    Fraunces_600SemiBold,
    Fraunces_700Bold,
    Fraunces_700Bold_Italic,
  });
  const fontsReady = fontsLoaded || fontError !== null;
  useEffect(() => {
    if (fontsReady) SplashScreen.hideAsync().catch(ignoreError('splash already hidden'));
  }, [fontsReady]);
  useEffect(() => {
    restoreLocale();
  }, []);
  if (!fontsReady) return null;

  return (
    <GestureHandlerRootView style={{ flex: 1 }}>
      <SafeAreaProvider>
        <KeyboardProvider>
          <ApiProvider>
            <StatusBar style="auto" />
            <ThemeProvider value={NAV_THEMES[scheme]}>
              <ToastProvider>
                <DialogProvider>
                  <RootStack />
                </DialogProvider>
              </ToastProvider>
            </ThemeProvider>
            <PushSetup />
            <PortalHost />
            <AppStatusGate />
          </ApiProvider>
        </KeyboardProvider>
      </SafeAreaProvider>
    </GestureHandlerRootView>
  );
}

export default wrapWithSentry(RootLayout);
