import { useRouter } from 'expo-router';
import { Apple, Mail, Phone } from 'lucide-react-native';
import { useEffect, useState } from 'react';
import { ActivityIndicator, ScrollView, View } from 'react-native';
import { Trans, useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { LogoMark } from '@/shared/ui/logo-mark';
import { Text } from '@/shared/ui/text';
import { isAppleAvailable } from '../apple';
import { isFacebookAvailable } from '../facebook';
import { isGoogleAvailable } from '../google';
import { openLegal } from '@/features/legal';
import { useSocialSignIn } from '../hooks/use-social-sign-in';
import { type AuthError, type AuthResult } from '../errors';
import { errorMessage } from '@/core/api';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { AnalyticsEvent, track } from '@/core/observability';
import { routes } from '@/core/navigation/routes';
import { COLORS } from '@/shared/theme/colors';

export function WelcomeScreen() {
  const { t } = useTranslation();
  const colors = useThemeColors();
  const router = useRouter();
  const [appleAvailable, setAppleAvailable] = useState(false);
  const googleAvailable = isGoogleAvailable();
  const facebookAvailable = isFacebookAvailable();
  const hasSocial = appleAvailable || googleAvailable || facebookAvailable;
  const social = useSocialSignIn();
  const { pending } = social;
  const [error, setError] = useState<AuthError | null>(null);
  const signIn = (run: () => Promise<AuthResult | null>) => async () => {
    setError(null);
    const result = await run();
    if (result && !result.ok) setError(result.error);
  };

  useEffect(() => {
    isAppleAvailable().then(setAppleAvailable, () => setAppleAvailable(false));
  }, []);

  return (
    <SafeAreaView className="flex-1 bg-background">
      <ScrollView
        contentContainerClassName="flex-grow justify-center px-5 py-6"
        keyboardShouldPersistTaps="handled"
      >
        <View className="gap-3 rounded-xl border border-border bg-card px-8 pb-7 pt-9 shadow-lg shadow-ink/10">
          <LogoMark />
          <View className="mb-3 mt-2 gap-2">
            <Text className="text-center font-display text-[26px]">{t('auth.welcome.tagline')}</Text>
            <Text className="text-center text-[15px] text-muted-foreground">
              {t('auth.welcome.subtitle')}
            </Text>
          </View>
          {error ? (
            <Text className="text-center font-semibold text-danger">{errorMessage(t, 'auth', error)}</Text>
          ) : null}
          {appleAvailable ? (
            <Button
              className="h-[50px] bg-black"
              disabled={pending !== null}
              onPress={signIn(social.signInWithApple)}
            >
              {pending === 'apple' ? (
                <ActivityIndicator color={COLORS.white} />
              ) : (
                <Apple size={20} color={COLORS.white} />
              )}
              <Text className="text-white">{t('auth.welcome.apple')}</Text>
            </Button>
          ) : null}
          {googleAvailable ? (
            <Button
              variant="outline"
              className="h-[50px]"
              disabled={pending !== null}
              onPress={signIn(social.signInWithGoogle)}
            >
              {pending === 'google' ? (
                <ActivityIndicator color={colors.primary} />
              ) : (
                <Text className="text-lg font-extrabold text-primary">G</Text>
              )}
              <Text>{t('auth.welcome.google')}</Text>
            </Button>
          ) : null}
          {facebookAvailable ? (
            <Button
              className="h-[50px] bg-facebook"
              disabled={pending !== null}
              onPress={signIn(social.signInWithFacebook)}
            >
              {pending === 'facebook' ? (
                <ActivityIndicator color={COLORS.white} />
              ) : (
                <Text className="text-lg font-extrabold text-white">f</Text>
              )}
              <Text className="text-white">{t('auth.welcome.facebook')}</Text>
            </Button>
          ) : null}
          {hasSocial ? (
            <View className="my-2 flex-row items-center gap-3.5">
              <View className="h-px flex-1 bg-border" />
              <Text className="text-xs font-bold tracking-widest text-muted-foreground">
                {t('auth.welcome.or')}
              </Text>
              <View className="h-px flex-1 bg-border" />
            </View>
          ) : null}
          <Button
            variant="primary"
            size="lg"
            disabled={pending !== null}
            onPress={() => {
              track(AnalyticsEvent.SIGN_IN_STARTED, { method: 'email' });
              router.push(routes.email);
            }}
          >
            <Mail size={20} color={COLORS.white} />
            <Text>{t('auth.welcome.email')}</Text>
          </Button>
          <Button
            variant="outline"
            size="lg"
            disabled={pending !== null}
            onPress={() => {
              track(AnalyticsEvent.SIGN_IN_STARTED, { method: 'phone' });
              router.push(routes.phone);
            }}
          >
            <Phone size={20} color={colors.ink} />
            <Text>{t('auth.welcome.phone')}</Text>
          </Button>
          <Text className="pt-3 text-center text-xs text-muted-foreground">
            <Trans
              t={t}
              i18nKey="auth.welcome.legal"
              components={{
                terms: (
                  <Text className="text-xs font-semibold text-primary" onPress={() => openLegal('terms')} />
                ),
                privacy: (
                  <Text className="text-xs font-semibold text-primary" onPress={() => openLegal('privacy')} />
                ),
              }}
            />
          </Text>
          <Text
            className="text-center text-xs font-semibold text-primary"
            onPress={() => router.push(routes.support())}
          >
            {t('auth.welcome.support')}
          </Text>
        </View>
      </ScrollView>
    </SafeAreaView>
  );
}
