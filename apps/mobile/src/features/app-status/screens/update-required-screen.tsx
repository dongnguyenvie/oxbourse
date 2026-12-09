import { Download } from 'lucide-react-native';
import { View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { openStore } from '../open-store';

/** APP-22: blocking, nothing else is reachable until the member updates. */
export function UpdateRequiredScreen({ storeUrl }: { storeUrl: string | null }) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  return (
    <SafeAreaView className="flex-1 bg-background">
      <View className="flex-1 items-center justify-center gap-4 px-8">
        <View className="size-20 items-center justify-center rounded-full bg-accent">
          <Download size={36} color={colors.primary} />
        </View>
        <Text className="text-center text-2xl font-extrabold">{t('appStatus.update.title')}</Text>
        <Text className="text-center text-muted-foreground">{t('appStatus.update.body')}</Text>
      </View>
      <View className="px-6 pb-6">
        <Button size="lg" disabled={!storeUrl} onPress={() => openStore(storeUrl)}>
          <Text>{t('appStatus.update.action')}</Text>
        </Button>
      </View>
    </SafeAreaView>
  );
}
