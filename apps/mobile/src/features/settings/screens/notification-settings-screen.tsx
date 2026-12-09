import { BellOff } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, Linking, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { LoadError } from '@/shared/components/load-error';
import { Button } from '@/shared/ui/button';
import { Separator } from '@/shared/ui/separator';
import { Switch } from '@/shared/ui/switch';
import { Text } from '@/shared/ui/text';
import {
  useMarketingEmailOptIn,
  useNotificationPreferences,
  usePushPermission,
  type PreferenceKey,
} from '@/features/notifications';
import { SettingsSection } from '../components/settings-row';
import { errorMessage, type ApiError, type Result } from '@/core/api';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

const KEYS: PreferenceKey[] = ['newMessage'];

/** NTF-11, NTF-13: per-type push toggles, with a way to the OS settings when push is off there; MKT-4: marketing email. */
export function NotificationSettingsScreen() {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const { preferences, loading, error: loadError, toggle, reload } = useNotificationPreferences();
  const { permission, request } = usePushPermission();
  const marketing = useMarketingEmailOptIn();
  const [saveError, setSaveError] = useState<ApiError | null>(null);
  const save = async (work: Promise<Result>) => {
    setSaveError(null);
    const result = await work;
    if (!result.ok) setSaveError(result.error);
  };

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-6 p-5 pb-12"
    >
      {permission === 'denied' || permission === 'undetermined' ? (
        <View className="gap-3 rounded-lg border border-border bg-card p-4">
          <View className="flex-row items-center gap-3">
            <BellOff size={22} color={colors.primary} />
            <Text className="flex-1 font-semibold">{t('notifications.settings.offTitle')}</Text>
          </View>
          <Text className="text-sm text-muted-foreground">
            {permission === 'denied'
              ? t('notifications.settings.deniedBody')
              : t('notifications.settings.askBody')}
          </Text>
          <Button
            size="sm"
            onPress={() => (permission === 'denied' ? void Linking.openSettings() : void request())}
          >
            <Text>
              {permission === 'denied' ? t('common.openSettings') : t('notifications.settings.turnOn')}
            </Text>
          </Button>
        </View>
      ) : null}

      {loading ? (
        <ActivityIndicator color={colors.primary} />
      ) : loadError ? (
        <LoadError
          title={t('notifications.settings.loadError')}
          error={loadError}
          ns="notifications"
          onRetry={reload}
        />
      ) : (
        <SettingsSection title={t('notifications.settings.section')}>
          {KEYS.map((key, index) => (
            <View key={key}>
              {index > 0 ? <Separator /> : null}
              <View className="flex-row items-center gap-4 py-3">
                <View className="flex-1 gap-0.5">
                  <Text>{t(`notifications.settings.types.${key}.title`)}</Text>
                  <Text className="text-xs text-muted-foreground">
                    {t(`notifications.settings.types.${key}.body`)}
                  </Text>
                </View>
                <Switch
                  checked={preferences[key]}
                  onCheckedChange={(value) => void save(toggle(key, value))}
                  aria-label={t(`notifications.settings.types.${key}.title`)}
                />
              </View>
            </View>
          ))}
        </SettingsSection>
      )}

      <Text className="px-1 text-xs text-muted-foreground">{t('notifications.settings.hint')}</Text>

      <SettingsSection title={t('notifications.settings.email.section')}>
        <View className="flex-row items-center gap-4 py-3">
          <View className="flex-1 gap-0.5">
            <Text>{t('notifications.settings.email.title')}</Text>
            <Text className="text-xs text-muted-foreground">{t('notifications.settings.email.body')}</Text>
          </View>
          <Switch
            checked={marketing.optIn}
            disabled={marketing.loading}
            onCheckedChange={(value) => void save(marketing.toggle(value))}
            aria-label={t('notifications.settings.email.title')}
          />
        </View>
      </SettingsSection>
      {saveError ? (
        <Text className="text-center text-sm text-danger">{errorMessage(t, 'notifications', saveError)}</Text>
      ) : null}
    </ScrollView>
  );
}
