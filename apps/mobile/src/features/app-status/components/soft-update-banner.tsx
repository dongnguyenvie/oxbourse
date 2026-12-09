import { Sparkles, X } from 'lucide-react-native';
import { Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Text } from '@/shared/ui/text';
import { openStore } from '../open-store';
import { COLORS } from '@/shared/theme/colors';

/** APP-23: a newer version is out; dismissing hides it for 7 days. */
export function SoftUpdateBanner({
  storeUrl,
  onDismiss,
}: {
  storeUrl: string | null;
  onDismiss: () => void;
}) {
  const { t } = useTranslation();
  const insets = useSafeAreaInsets();
  return (
    <View
      pointerEvents="box-none"
      className="absolute inset-x-0 top-0 px-3"
      style={{ paddingTop: insets.top + 4 }}
    >
      <View className="flex-row items-center gap-3 rounded-lg bg-primary px-4 py-3 shadow-lg shadow-black/20">
        <Sparkles size={18} color={COLORS.white} />
        <Pressable className="flex-1" onPress={() => openStore(storeUrl)} disabled={!storeUrl} role="button">
          <Text className="font-semibold text-primary-foreground">{t('appStatus.softUpdate.title')}</Text>
          {storeUrl ? (
            <Text className="text-xs text-primary-foreground/80">{t('appStatus.softUpdate.action')}</Text>
          ) : null}
        </Pressable>
        <Pressable
          onPress={onDismiss}
          hitSlop={10}
          role="button"
          aria-label={t('appStatus.softUpdate.dismiss')}
        >
          <X size={18} color={COLORS.white} />
        </Pressable>
      </View>
    </View>
  );
}
