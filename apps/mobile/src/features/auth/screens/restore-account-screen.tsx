import { useRouter } from 'expo-router';
import { RotateCcw } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { useRestoreAccount } from '../hooks/use-restore-account';
import { errorMessage } from '@/core/api';
import { routes } from '@/core/navigation/routes';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { formatDate } from '@/shared/utils/format-date';
import { COLORS } from '@/shared/theme/colors';

/** Route params of `/restore` (`routes.restore`). */
export type RestoreAccountParams = { purgeAt: string; restoreToken: string };

/**
 * ACC-62: sign-in hit a deleted account within its 30 days. Restoring signs in with the token
 * from the error; the root layout then routes to onboarding or the tabs.
 */
export function RestoreAccountScreen({ purgeAt, restoreToken }: RestoreAccountParams) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const router = useRouter();
  const [error, setError] = useState<string | null>(null);
  const { restoreAccount, pending } = useRestoreAccount();
  const date = purgeAt ? formatDate(purgeAt) : '';

  async function restore() {
    if (!restoreToken) return;
    setError(null);
    const result = await restoreAccount(restoreToken);
    if (!result.ok) setError(errorMessage(t, 'auth', result.error));
  }

  const leave = () => (router.canGoBack() ? router.dismissAll() : router.replace(routes.welcome));

  return (
    <SafeAreaView className="flex-1 bg-background">
      <View className="flex-1 items-center justify-center gap-4 px-8">
        <View className="size-20 items-center justify-center rounded-full bg-accent">
          <RotateCcw size={40} color={colors.primary} />
        </View>
        <Text className="text-center font-display text-2xl">{t('auth.restore.title')}</Text>
        <Text className="text-center text-muted-foreground">
          {restoreToken ? t('auth.restore.body', { date }) : t('auth.restore.unavailable')}
        </Text>
        {error ? <Text className="text-center text-danger">{error}</Text> : null}
      </View>
      <View className="gap-2 px-6 pb-6">
        {restoreToken ? (
          <Button variant="primary" size="lg" disabled={pending} onPress={restore}>
            {pending ? <ActivityIndicator color={COLORS.white} /> : null}
            <Text>{t('auth.restore.submit')}</Text>
          </Button>
        ) : null}
        <Button variant="ghost" onPress={leave}>
          <Text>{t('common.notNow')}</Text>
        </Button>
      </View>
    </SafeAreaView>
  );
}
