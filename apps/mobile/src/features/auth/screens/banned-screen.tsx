import { APPEAL_MESSAGE, AppealStatus } from '@repo/core';
import { useRouter } from 'expo-router';
import { ShieldAlert } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Button } from '@/shared/ui/button';
import { Input } from '@/shared/ui/input';
import { Text } from '@/shared/ui/text';
import { openLegal } from '@/features/legal';
import { useSubmitBanAppeal } from '../hooks/use-submit-ban-appeal';
import { errorMessage } from '@/core/api';
import { routes } from '@/core/navigation/routes';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { formatDate } from '@/shared/utils/format-date';
import { COLORS } from '@/shared/theme/colors';

/** Sanction reason keys with a label (admin's SANCTION_REASONS); anything else reads "Other". */
const REASONS = new Set([
  'fake_profile',
  'harassment',
  'inappropriate_messages',
  'inappropriate_photos',
  'offline_behavior',
  'spam_scam',
  'underage',
  'other',
]);

/** Route params of `/banned`, from the refused sign-in (`routes.banned`). */
export type BannedParams = {
  code: string;
  until: string;
  reasonCategory: string;
  appealStatus: string;
  appealToken: string;
};

/**
 * MOD-89: sign-in was refused with `ACCOUNT_BANNED` or `ACCOUNT_SUSPENDED`. Shows the reason,
 * the Community Guidelines and, depending on `appealStatus`, the appeal form or where the appeal stands.
 */
export function BannedScreen(params: BannedParams) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const router = useRouter();
  const [message, setMessage] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [sent, setSent] = useState(false);
  const { submitBanAppeal, pending } = useSubmitBanAppeal();

  const suspended = params.code === 'ACCOUNT_SUSPENDED';
  const until = params.until ? formatDate(params.until) : '';
  const reason =
    params.reasonCategory && REASONS.has(params.reasonCategory) ? params.reasonCategory : 'other';
  const canAppeal = params.appealStatus === AppealStatus.NONE && !!params.appealToken && !sent;
  const length = message.trim().length;

  async function send() {
    if (!params.appealToken) return;
    if (length < APPEAL_MESSAGE.min) {
      setError(t('auth.banned.errors.MESSAGE_LENGTH', { min: APPEAL_MESSAGE.min }));
      return;
    }
    setError(null);
    const result = await submitBanAppeal(params.appealToken, message.trim());
    if (result.ok) return setSent(true);
    setError(errorMessage(t, ['auth.banned', 'auth'], result.error, { min: APPEAL_MESSAGE.min }));
  }

  const leave = () => (router.canGoBack() ? router.dismissAll() : router.replace(routes.welcome));

  function status() {
    if (sent) return t('auth.banned.sent');
    if (params.appealStatus === AppealStatus.PENDING) return t('auth.banned.pending');
    if (params.appealStatus === AppealStatus.UPHELD) return t('auth.banned.upheld');
    if (params.appealStatus === AppealStatus.NONE || params.appealStatus === AppealStatus.OVERTURNED)
      return null;
    return t('auth.banned.unavailable');
  }
  const statusText = status();

  return (
    <SafeAreaView className="flex-1 bg-background">
      <KeyboardView>
        <ScrollView contentContainerClassName="grow gap-4 px-6 py-8" keyboardShouldPersistTaps="handled">
          <View className="items-center gap-4">
            <View className="size-20 items-center justify-center rounded-full bg-accent">
              <ShieldAlert size={40} color={colors.primary} />
            </View>
            <Text className="text-center font-display text-2xl">
              {suspended ? t('auth.banned.suspendedTitle', { date: until }) : t('auth.banned.title')}
            </Text>
            <Text className="text-center text-muted-foreground">
              {t('auth.banned.reason', { reason: t(`auth.banned.reasons.${reason}`) })}
            </Text>
            <Text
              className="text-center font-semibold text-primary underline"
              onPress={() => openLegal('community-guidelines')}
            >
              {t('auth.banned.guidelines')}
            </Text>
          </View>

          {statusText ? <Text className="text-center">{statusText}</Text> : null}
          {params.appealStatus === AppealStatus.UNAVAILABLE && !sent ? (
            <Text
              className="text-center font-semibold text-primary underline"
              onPress={() => router.push(routes.support())}
            >
              {t('auth.banned.contactSupport')}
            </Text>
          ) : null}

          {canAppeal ? (
            <View className="gap-2">
              <Text className="font-semibold">{t('auth.banned.appealTitle')}</Text>
              <Text className="text-sm text-muted-foreground">{t('auth.banned.appealHint')}</Text>
              <Input
                value={message}
                onChangeText={setMessage}
                multiline
                maxLength={APPEAL_MESSAGE.max}
                textAlignVertical="top"
                placeholder={t('auth.banned.placeholder')}
                aria-label={t('auth.banned.appealTitle')}
                className="h-auto min-h-40 py-3"
              />
              <Text className="self-end text-xs text-muted-foreground">
                {message.length} / {APPEAL_MESSAGE.max}
              </Text>
              {error ? <Text className="text-sm text-danger">{error}</Text> : null}
            </View>
          ) : null}
        </ScrollView>
        <View className="gap-2 px-6 pb-6">
          {canAppeal ? (
            <Button variant="primary" size="lg" disabled={pending} onPress={send}>
              {pending ? <ActivityIndicator color={COLORS.white} /> : null}
              <Text>{t('auth.banned.submit')}</Text>
            </Button>
          ) : null}
          <Button variant="ghost" onPress={leave}>
            <Text>{t('common.close')}</Text>
          </Button>
        </View>
      </KeyboardView>
    </SafeAreaView>
  );
}
