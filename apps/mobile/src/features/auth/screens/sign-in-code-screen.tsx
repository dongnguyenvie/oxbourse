import { useRouter } from 'expo-router';
import { ArrowLeft } from 'lucide-react-native';
import { useEffect, useState } from 'react';
import { ActivityIndicator, Linking, Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { OTP, smsSandboxAddress, smsSandboxSearchUrl } from '@repo/core';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Button } from '@/shared/ui/button';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { Text } from '@/shared/ui/text';
import { OtpInput } from '../components/otp-input';
import { useRequestEmailOtp } from '../hooks/use-request-email-otp';
import { useRequestPhoneOtp } from '../hooks/use-request-phone-otp';
import { useVerifyEmailOtp } from '../hooks/use-verify-email-otp';
import { useVerifyPhoneOtp } from '../hooks/use-verify-phone-otp';
import { errorMessage } from '@/core/api';
import { COLORS } from '@/shared/theme/colors';
import { DEMO_INBOX_URL, DEMO_SMS_EMAIL_DOMAIN } from '@/core/config';
import { ignoreError } from '@/core/observability';

const CODE_LENGTH = OTP.codeLength;

function secondsUntil(iso: string | undefined, now: number) {
  if (!iso) return 0;
  return Math.max(0, Math.ceil((new Date(iso).getTime() - now) / 1000));
}

/** Route params of `/code` (`routes.code`): the address the code went to and its challenge. */
export type SignInCodeParams = {
  email?: string;
  phone?: string;
  country?: string;
  label?: string;
  /** ACC-152: the number the API normalised, for the demo inbox hint (ACC-160). */
  e164?: string;
  challengeId: string;
  resendAvailableAt: string;
};

export function SignInCodeScreen(params: SignInCodeParams) {
  const { t } = useTranslation();
  const colors = useThemeColors();
  const router = useRouter();
  // ACC-152: the same screen serves the SMS code; `phone` marks that flow.
  const isPhone = !!params.phone;
  const [challengeId, setChallengeId] = useState(params.challengeId);
  const [resendAt, setResendAt] = useState(params.resendAvailableAt);
  const [code, setCode] = useState('');
  const [error, setError] = useState<string | null>(null);
  // Locked or expired challenge: only a new code helps (ACC-4, ACC-6).
  const [dead, setDead] = useState(false);
  const [now, setNow] = useState(Date.now());
  const { requestEmailOtp, pending: resending } = useRequestEmailOtp();
  const { requestPhoneOtp, pending: resendingPhone } = useRequestPhoneOtp();
  const { verifyEmailOtp, pending: verifyingEmail } = useVerifyEmailOtp();
  const { verifyPhoneOtp, pending: verifyingPhone } = useVerifyPhoneOtp();
  const verifying = verifyingEmail || verifyingPhone;
  const wait = secondsUntil(resendAt, now);
  // ACC-160: on a demo build the SMS lands in the demo inbox (ACC-155); no hint elsewhere.
  const demoInboxUrl = DEMO_INBOX_URL;
  const demoAddress =
    isPhone && demoInboxUrl && params.e164 ? smsSandboxAddress(params.e164, DEMO_SMS_EMAIL_DOMAIN) : null;

  useEffect(() => {
    if (wait <= 0) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [wait > 0]);

  async function verify(value: string) {
    if (value.length !== CODE_LENGTH || dead) return;
    setError(null);
    const result = isPhone
      ? await verifyPhoneOtp(challengeId, value)
      : await verifyEmailOtp(challengeId, value);
    // On success the root layout routes on the new session.
    if (result.ok) return;
    setCode('');
    setError(errorMessage(t, 'auth', result.error));
    if (result.error.code === 'OTP_LOCKED' || result.error.code === 'OTP_EXPIRED') setDead(true);
  }

  async function resend() {
    setError(null);
    const result = isPhone
      ? await requestPhoneOtp(params.phone ?? '', params.country ?? 'VN')
      : await requestEmailOtp(params.email ?? '');
    if (!result.ok) {
      setError(errorMessage(t, 'auth', result.error));
      if (result.error.retryAfterSeconds)
        setResendAt(new Date(Date.now() + result.error.retryAfterSeconds * 1000).toISOString());
      return;
    }
    setChallengeId(result.value.challengeId);
    setResendAt(result.value.resendAvailableAt);
    setNow(Date.now());
    setDead(false);
    setCode('');
  }

  function onChange(text: string) {
    const digits = text.replace(/\D/g, '').slice(0, CODE_LENGTH);
    setCode(digits);
    if (digits.length === CODE_LENGTH) verify(digits);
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
            <Text className="font-display text-3xl">{t('auth.code.title')}</Text>
            <Text className="text-muted-foreground">
              {isPhone
                ? t('auth.code.subtitlePhone', { phone: params.label })
                : t('auth.code.subtitle', { email: params.email })}
            </Text>
          </View>
          {demoAddress && demoInboxUrl ? (
            <Pressable
              accessibilityRole="link"
              onPress={() =>
                void Linking.openURL(smsSandboxSearchUrl(demoInboxUrl, demoAddress)).catch(
                  ignoreError('no app handles the demo inbox link'),
                )
              }
            >
              <Text className="text-sm text-muted-foreground">
                {t('auth.code.demoInbox', { address: demoAddress })}{' '}
                <Text className="text-sm font-semibold text-primary underline">
                  {t('auth.code.demoInboxOpen')}
                </Text>
              </Text>
            </Pressable>
          ) : null}
          <OtpInput value={code} onChangeText={onChange} autoFocus editable={!dead && !verifying} />
          {error ? <Text className="text-danger">{error}</Text> : null}
          <Button variant="ghost" disabled={wait > 0 || resending || resendingPhone} onPress={resend}>
            {resending || resendingPhone ? <ActivityIndicator /> : null}
            <Text className="text-primary">
              {wait > 0 ? t('auth.code.resendIn', { seconds: wait }) : t('auth.code.resend')}
            </Text>
          </Button>
        </View>
        <View className="px-6 pb-6">
          <Button
            variant="primary"
            size="lg"
            disabled={code.length !== CODE_LENGTH || verifying || dead}
            onPress={() => verify(code)}
          >
            {verifying ? <ActivityIndicator color={COLORS.white} /> : null}
            <Text>{t('common.continue')}</Text>
          </Button>
        </View>
      </KeyboardView>
    </SafeAreaView>
  );
}
