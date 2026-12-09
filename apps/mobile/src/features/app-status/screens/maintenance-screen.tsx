import { Wrench } from 'lucide-react-native';
import { ActivityIndicator, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import type { Maintenance } from '../app-status-store';
import { formatDateTime } from '@/shared/utils/format-date';

/** The admin's message in the current language, falling back to the other one, then to ours. */
function pickMessage(maintenance: Maintenance, language: string): string | null {
  const [first, second] =
    language === 'vi'
      ? [maintenance.messageVi, maintenance.messageEn]
      : [maintenance.messageEn, maintenance.messageVi];
  return first?.trim() || second?.trim() || null;
}

/** APP-25: blocking; the gate retries every 30 s and Retry checks at once. */
export function MaintenanceScreen({
  maintenance,
  retrying,
  onRetry,
}: {
  maintenance: Maintenance;
  retrying: boolean;
  onRetry: () => void;
}) {
  const colors = useThemeColors();
  const { t, i18n } = useTranslation();
  const endsAt = maintenance.endsAt ? new Date(maintenance.endsAt) : null;
  const until = endsAt && endsAt.getTime() > Date.now() ? formatDateTime(endsAt) : null;

  return (
    <SafeAreaView className="flex-1 bg-background">
      <View className="flex-1 items-center justify-center gap-4 px-8">
        <View className="size-20 items-center justify-center rounded-full bg-accent">
          <Wrench size={36} color={colors.primary} />
        </View>
        <Text className="text-center text-2xl font-extrabold">{t('appStatus.maintenance.title')}</Text>
        <Text className="text-center text-muted-foreground">
          {pickMessage(maintenance, i18n.language) ?? t('appStatus.maintenance.body')}
        </Text>
        {until ? (
          <Text className="text-center font-semibold">
            {t('appStatus.maintenance.until', { time: until })}
          </Text>
        ) : null}
      </View>
      <View className="px-6 pb-6">
        <Button size="lg" variant="outline" disabled={retrying} onPress={onRetry}>
          {retrying ? <ActivityIndicator color={colors.primary} /> : null}
          <Text>{t('common.retry')}</Text>
        </Button>
      </View>
    </SafeAreaView>
  );
}
