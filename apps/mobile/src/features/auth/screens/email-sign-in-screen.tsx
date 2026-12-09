import { useRouter } from 'expo-router';
import { ArrowLeft } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Button } from '@/shared/ui/button';
import { Input } from '@/shared/ui/input';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { Text } from '@/shared/ui/text';
import { useRequestEmailOtp } from '../hooks/use-request-email-otp';
import { errorMessage } from '@/core/api';
import { routes } from '@/core/navigation/routes';
import { COLORS } from '@/shared/theme/colors';

const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export function EmailSignInScreen() {
  const { t } = useTranslation();
  const colors = useThemeColors();
  const router = useRouter();
  const [email, setEmail] = useState('');
  const [error, setError] = useState<string | null>(null);
  const { requestEmailOtp, pending } = useRequestEmailOtp();
  const trimmed = email.trim().toLowerCase();

  async function submit() {
    if (!EMAIL_PATTERN.test(trimmed)) {
      setError(t('auth.errors.INVALID_EMAIL'));
      return;
    }
    setError(null);
    const result = await requestEmailOtp(trimmed);
    if (!result.ok) {
      setError(errorMessage(t, 'auth', result.error));
      return;
    }
    router.push(
      routes.code({
        email: trimmed,
        challengeId: result.value.challengeId,
        resendAvailableAt: result.value.resendAvailableAt,
      }),
    );
  }

  return (
    <SafeAreaView className="flex-1 bg-background">
      <KeyboardView>
        <View className="flex-1 gap-6 px-6 pt-2">
          <Pressable
            className="size-10 justify-center"
            onPress={() => router.back()}
            aria-label={t('common.back')}
          >
            <ArrowLeft size={24} color={colors.ink} />
          </Pressable>
          <View className="gap-2">
            <Text className="font-display text-3xl">{t('auth.email.title')}</Text>
            <Text className="text-muted-foreground">{t('auth.email.subtitle')}</Text>
          </View>
          <Input
            value={email}
            onChangeText={setEmail}
            placeholder={t('auth.email.placeholder')}
            keyboardType="email-address"
            textContentType="emailAddress"
            autoComplete="email"
            autoCapitalize="none"
            autoCorrect={false}
            autoFocus
            returnKeyType="send"
            onSubmitEditing={submit}
          />
          {error ? <Text className="text-danger">{error}</Text> : null}
        </View>
        <View className="px-6 pb-6">
          <Button variant="primary" size="lg" disabled={pending || trimmed.length === 0} onPress={submit}>
            {pending ? <ActivityIndicator color={COLORS.white} /> : null}
            <Text>{t('common.sendCode')}</Text>
          </Button>
        </View>
      </KeyboardView>
    </SafeAreaView>
  );
}
