import { SUPPORT_MESSAGE, SupportCategory } from '@repo/core';
import { useRouter } from 'expo-router';
import { Image } from 'expo-image';
import { CircleCheck, ImagePlus, X } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, Pressable, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { Input } from '@/shared/ui/input';
import { Text } from '@/shared/ui/text';
import { useSessionState } from '@/core/session';
import { errorMessage } from '@/core/api';
import { cn } from '@/shared/utils/cn';
import { SUPPORT_CATEGORIES } from '../categories';
import { pickScreenshot } from '../screenshot';
import { useSubmitSupport } from '../hooks/use-submit-support';
import { reportError } from '@/core/observability';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { COLORS } from '@/shared/theme/colors';

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** APP-15..18: category, message and email (prefilled when signed in, required when signed out); APP-20b: a screenshot when signed in. */
export function SupportForm({ initialCategory }: { initialCategory?: SupportCategory }) {
  const colors = useThemeColors();
  const { t, i18n } = useTranslation();
  const router = useRouter();
  const { status, member } = useSessionState();
  const signedIn = status === 'signedIn';
  const { submit, pending } = useSubmitSupport();
  const [category, setCategory] = useState<SupportCategory | null>(initialCategory ?? null);
  const [message, setMessage] = useState('');
  const [email, setEmail] = useState(member?.email ?? '');
  const [error, setError] = useState<string | null>(null);
  const [sent, setSent] = useState(false);
  const [screenshot, setScreenshot] = useState<string | null>(null);

  async function addScreenshot() {
    setError(null);
    const picked = await pickScreenshot().catch((e) => {
      reportError(e, 'support.screenshot');
      return null;
    });
    if (picked) setScreenshot(picked.uri);
  }

  async function send() {
    setError(null);
    const address = email.trim().toLowerCase();
    if (!category) return setError(t('support.validation.category'));
    if (message.trim().length < SUPPORT_MESSAGE.min)
      return setError(t('support.validation.messageShort', { count: SUPPORT_MESSAGE.min }));
    if (address ? !EMAIL.test(address) : !signedIn) return setError(t('support.validation.email'));
    const result = await submit({
      category,
      message: message.trim(),
      email: address || null,
      locale: i18n.language,
      screenshotUri: signedIn ? screenshot : null,
    });
    if (!result.ok) return setError(errorMessage(t, 'support', result.error));
    setSent(true);
  }

  if (sent) {
    return (
      <View className="flex-1 items-center justify-center gap-4 bg-background px-8">
        <CircleCheck size={56} color={colors.primary} />
        <Text className="text-center font-display text-2xl">{t('support.sent.title')}</Text>
        <Text className="text-center text-muted-foreground">{t('support.sent.body')}</Text>
        <Button variant="primary" size="lg" className="mt-4 self-stretch" onPress={() => router.back()}>
          <Text>{t('common.done')}</Text>
        </Button>
      </View>
    );
  }

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-5 p-5 pb-12"
      keyboardShouldPersistTaps="handled"
    >
      <Text className="text-muted-foreground">{t('support.intro')}</Text>

      <View className="gap-2">
        <Text className="font-semibold">{t('support.category')}</Text>
        <View className="flex-row flex-wrap gap-2" role="radiogroup">
          {SUPPORT_CATEGORIES.map((value) => (
            <Pressable
              key={value}
              role="radio"
              aria-checked={category === value}
              onPress={() => setCategory(value)}
              className={cn(
                'rounded-full border px-4 py-2',
                category === value ? 'border-primary bg-primary' : 'border-border bg-card',
              )}
            >
              <Text className={cn('text-sm', category === value && 'font-semibold text-primary-foreground')}>
                {t(`support.categories.${value}`)}
              </Text>
            </Pressable>
          ))}
        </View>
        {category === SupportCategory.SAFETY ? (
          <Text className="text-sm text-muted-foreground">{t('support.safetyHint')}</Text>
        ) : null}
      </View>

      <View className="gap-2">
        <Text className="font-semibold">{t('support.message')}</Text>
        <Input
          value={message}
          onChangeText={setMessage}
          multiline
          maxLength={SUPPORT_MESSAGE.max}
          textAlignVertical="top"
          placeholder={t('support.messagePlaceholder')}
          aria-label={t('support.message')}
          className="h-auto min-h-40 py-3"
        />
        <Text className="self-end text-xs text-muted-foreground">
          {message.length} / {SUPPORT_MESSAGE.max}
        </Text>
      </View>

      <View className="gap-2">
        <Text className="font-semibold">{signedIn ? t('support.emailOptional') : t('support.email')}</Text>
        <Input
          value={email}
          onChangeText={setEmail}
          placeholder={t('auth.email.placeholder')}
          keyboardType="email-address"
          autoCapitalize="none"
          autoComplete="email"
          aria-label={t('support.email')}
        />
        <Text className="text-xs text-muted-foreground">{t('support.deviceNote')}</Text>
      </View>

      {signedIn ? (
        <View className="gap-2">
          <Text className="font-semibold">{t('support.screenshot.label')}</Text>
          {screenshot ? (
            <View className="self-start">
              <Image
                source={{ uri: screenshot }}
                contentFit="cover"
                style={{ width: 96, height: 160, borderRadius: 8 }}
              />
              <Pressable
                onPress={() => setScreenshot(null)}
                aria-label={t('support.screenshot.remove')}
                role="button"
                className="absolute -right-2 -top-2 rounded-full bg-foreground p-1"
              >
                <X size={14} color={COLORS.white} />
              </Pressable>
            </View>
          ) : (
            <Button variant="outline" className="self-start" onPress={addScreenshot}>
              <ImagePlus size={18} color={colors.primary} />
              <Text>{t('support.screenshot.add')}</Text>
            </Button>
          )}
          <Text className="text-xs text-muted-foreground">{t('support.screenshot.hint')}</Text>
        </View>
      ) : null}

      {error ? <Text className="text-sm text-danger">{error}</Text> : null}

      <Button variant="primary" size="lg" disabled={pending} onPress={send}>
        {pending ? <ActivityIndicator color={COLORS.white} /> : null}
        <Text>{t('support.submit')}</Text>
      </Button>
    </ScrollView>
  );
}
