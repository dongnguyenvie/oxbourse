import { Bell } from 'lucide-react-native';
import { Modal, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

/** NTF-11: the soft pre-prompt that explains push before the OS asks. */
export function PushPrompt({
  open,
  onAllow,
  onSkip,
}: {
  open: boolean;
  onAllow: () => void;
  onSkip: () => void;
}) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  return (
    <Modal visible={open} animationType="slide" presentationStyle="fullScreen" onRequestClose={onSkip}>
      <SafeAreaView className="flex-1 bg-background px-6">
        <View className="flex-1 items-center justify-center gap-5">
          <View className="size-24 items-center justify-center rounded-full bg-accent">
            <Bell size={48} color={colors.primary} />
          </View>
          <Text className="text-center text-3xl font-extrabold">{t('notifications.prompt.title')}</Text>
          <Text className="text-center text-muted-foreground">{t('notifications.prompt.body')}</Text>
        </View>
        <View className="gap-3 pb-6">
          <Button onPress={onAllow}>
            <Text>{t('notifications.prompt.allow')}</Text>
          </Button>
          <Button variant="ghost" onPress={onSkip}>
            <Text>{t('common.notNow')}</Text>
          </Button>
        </View>
      </SafeAreaView>
    </Modal>
  );
}
