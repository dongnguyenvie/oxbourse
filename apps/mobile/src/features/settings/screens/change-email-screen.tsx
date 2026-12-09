import { useRouter } from 'expo-router';
import { useEffect, useState } from 'react';
import { ActivityIndicator, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { type Locale, OTP } from '@repo/core';
import { Button } from '@/shared/ui/button';
import { Input } from '@/shared/ui/input';
import { OtpInput } from '@/features/auth';
import { Text } from '@/shared/ui/text';
import { useEmailChange } from '../hooks/use-email-change';
import { useSettingsMe } from '../hooks/use-settings-me';
import { errorMessage } from '@/core/api';
import { COLORS } from '@/shared/theme/colors';

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const CODE_LENGTH = OTP.codeLength;

/** ACC-47: new address → 6-digit code sent there → the account email is replaced. */
export function ChangeEmailScreen() {
  const { t, i18n } = useTranslation();
  const router = useRouter();
  const { email: current } = useSettingsMe();
  const { request, confirm, pending } = useEmailChange();
  const [email, setEmail] = useState('');
  const [code, setCode] = useState('');
  const [sentTo, setSentTo] = useState<string | null>(null);
  const [resendAt, setResendAt] = useState(0);
  const [now, setNow] = useState(Date.now());
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!sentTo) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [sentTo]);

  async function send(address: string) {
    setError(null);
    const normalized = address.trim().toLowerCase();
    if (!EMAIL.test(normalized)) return setError(t('auth.errors.INVALID_EMAIL'));
    const result = await request(normalized, i18n.language as Locale);
    if (!result.ok) return setError(errorMessage(t, ['settings', 'auth'], result.error));
    setSentTo(normalized);
    setCode('');
    setResendAt(new Date(result.value.resendAvailableAt).getTime());
    setNow(Date.now());
  }

  async function submit(value: string) {
    setError(null);
    const result = await confirm(value);
    if (!result.ok) return setError(errorMessage(t, ['settings', 'auth'], result.error));
    router.back();
  }

  const wait = Math.max(0, Math.ceil((resendAt - now) / 1000));

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-4 p-5"
      keyboardShouldPersistTaps="handled"
    >
      {!sentTo ? (
        <>
          <Text className="text-muted-foreground">
            {current ? t('settings.email.current', { email: current }) : t('settings.email.none')}
          </Text>
          <Input
            value={email}
            onChangeText={setEmail}
            placeholder={t('auth.email.placeholder')}
            keyboardType="email-address"
            autoCapitalize="none"
            autoComplete="email"
            autoFocus
            aria-label={t('settings.email.newLabel')}
          />
          <Text className="text-sm text-muted-foreground">{t('settings.email.hint')}</Text>
          {error ? <Text className="text-sm text-danger">{error}</Text> : null}
          <Button onPress={() => void send(email)} disabled={pending || !email.trim()}>
            {pending ? <ActivityIndicator color={COLORS.white} /> : <Text>{t('common.sendCode')}</Text>}
          </Button>
        </>
      ) : (
        <>
          <Text className="text-muted-foreground">{t('auth.code.subtitle', { email: sentTo })}</Text>
          <OtpInput
            value={code}
            onChangeText={(text) => {
              const digits = text.replace(/\D/g, '').slice(0, CODE_LENGTH);
              setCode(digits);
              if (digits.length === CODE_LENGTH) void submit(digits);
            }}
            autoFocus
          />
          {error ? <Text className="text-sm text-danger">{error}</Text> : null}
          <Button
            variant="primary"
            onPress={() => void submit(code)}
            disabled={pending || code.length !== CODE_LENGTH}
          >
            {pending ? <ActivityIndicator color={COLORS.white} /> : <Text>{t('common.confirm')}</Text>}
          </Button>
          <View className="items-center">
            <Button variant="ghost" onPress={() => void send(sentTo)} disabled={pending || wait > 0}>
              <Text>{wait > 0 ? t('auth.code.resendIn', { seconds: wait }) : t('auth.code.resend')}</Text>
            </Button>
            <Button variant="ghost" onPress={() => setSentTo(null)}>
              <Text>{t('settings.email.another')}</Text>
            </Button>
          </View>
        </>
      )}
    </ScrollView>
  );
}
