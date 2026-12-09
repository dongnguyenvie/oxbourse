import type { Locale } from '@repo/core';
import { useRouter } from 'expo-router';
import { useEffect, useState } from 'react';
import { ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { useToast } from '@/shared/components/toast';
import { useDialog } from '@/shared/components/confirm-dialog';
import { Separator } from '@/shared/ui/separator';
import { Switch } from '@/shared/ui/switch';
import { Tabs, TabsList, TabsTrigger } from '@/shared/ui/tabs';
import { Text } from '@/shared/ui/text';
import { openLegal } from '@/features/legal';
import { useSession } from '@/core/session';
import { appVersionLabel } from '../app-version';
import { SettingsRow, SettingsSection } from '../components/settings-row';
import { useChangeLanguage } from '../hooks/use-change-language';
import { useSettingsMe } from '../hooks/use-settings-me';
import { useSignOutEverywhere } from '../hooks/use-sign-out-everywhere';
import { getAnalyticsConsent, setAnalyticsConsent } from '@/core/observability';
import { errorMessage } from '@/core/api';
import { routes } from '@/core/navigation/routes';

export function SettingsScreen() {
  const { t, i18n } = useTranslation();
  const router = useRouter();
  const { email, phone, identities } = useSettingsMe();
  const { changeLanguage } = useChangeLanguage();
  const { signOut } = useSession();
  const { signOutEverywhere } = useSignOutEverywhere();
  const [analytics, setAnalytics] = useState(false);
  const dialog = useDialog();
  const toast = useToast();

  useEffect(() => {
    void getAnalyticsConsent().then(setAnalytics);
  }, []);

  function toggleAnalytics(next: boolean) {
    setAnalytics(next);
    void setAnalyticsConsent(next);
  }

  async function confirmSignOut() {
    const ok = await dialog.confirm({
      title: t('settings.signOut.title'),
      body: t('settings.signOut.body'),
      confirmLabel: t('common.signOut'),
      destructive: true,
    });
    if (ok) void signOut();
  }

  async function confirmSignOutEverywhere() {
    const ok = await dialog.confirm({
      title: t('settings.signOutEverywhere.title'),
      body: t('settings.signOutEverywhere.body'),
      confirmLabel: t('settings.signOutEverywhere.confirm'),
      destructive: true,
    });
    if (!ok) return;
    const result = await signOutEverywhere();
    if (!result.ok) toast.show(errorMessage(t, ['settings', 'auth'], result.error));
  }

  const methods = identities.map((i) => t(`settings.methods.providers.${i.provider}`)).join(', ');

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-6 p-5 pb-12"
    >
      <SettingsSection title={t('settings.sections.account')}>
        <SettingsRow
          label={t('settings.email.row')}
          value={email}
          onPress={() => router.push(routes.settingsEmail)}
        />
        <Separator />
        <SettingsRow
          label={t('settings.phone.row')}
          value={phone ?? t('settings.phone.add')}
          onPress={() => router.push(routes.settingsPhone)}
        />
        <Separator />
        <SettingsRow
          label={t('settings.methods.title')}
          value={methods}
          onPress={() => router.push(routes.signInMethods)}
        />
      </SettingsSection>

      <SettingsSection title={t('settings.sections.app')}>
        <SettingsRow label={t('subscriptions.settings.row')} onPress={() => router.push(routes.paywall)} />
        <Separator />
        <SettingsRow
          label={t('notifications.settings.title')}
          onPress={() => router.push(routes.notificationSettings)}
        />
        <Separator />
        <View className="gap-2 py-3">
          <Text>{t('common.language')}</Text>
          <Tabs value={i18n.language} onValueChange={(v) => void changeLanguage(v as Locale)}>
            <TabsList>
              <TabsTrigger value="en">
                <Text>{t('common.english')}</Text>
              </TabsTrigger>
              <TabsTrigger value="vi">
                <Text>{t('common.vietnamese')}</Text>
              </TabsTrigger>
            </TabsList>
          </Tabs>
        </View>
        <Separator />
        <View className="flex-row items-center gap-4 py-3">
          <View className="flex-1 gap-0.5">
            <Text>{t('settings.analytics.title')}</Text>
            <Text className="text-xs text-muted-foreground">{t('settings.analytics.body')}</Text>
          </View>
          <Switch
            checked={analytics}
            onCheckedChange={toggleAnalytics}
            aria-label={t('settings.analytics.title')}
          />
        </View>
      </SettingsSection>

      <SettingsSection title={t('settings.sections.help')}>
        <SettingsRow label={t('support.contactRow')} onPress={() => router.push(routes.support())} />
        <Separator />
        <SettingsRow
          label={t('support.feedbackRow')}
          onPress={() => router.push(routes.support('FEEDBACK'))}
        />
      </SettingsSection>

      <SettingsSection title={t('settings.sections.legal')}>
        <SettingsRow label={t('legal.titles.terms')} onPress={() => openLegal('terms')} />
        <Separator />
        <SettingsRow label={t('legal.titles.privacy')} onPress={() => openLegal('privacy')} />
        <Separator />
        <SettingsRow
          label={t('legal.titles.community-guidelines')}
          onPress={() => openLegal('community-guidelines')}
        />
      </SettingsSection>

      <SettingsSection>
        <SettingsRow label={t('common.signOut')} onPress={confirmSignOut} />
        <Separator />
        <SettingsRow label={t('settings.signOutEverywhere.row')} onPress={confirmSignOutEverywhere} />
      </SettingsSection>

      <SettingsSection>
        <SettingsRow label={t('settings.dataExport.row')} onPress={() => router.push(routes.dataExport)} />
        <Separator />
        <SettingsRow
          label={t('settings.delete.row')}
          destructive
          onPress={() => router.push(routes.deleteAccount)}
        />
      </SettingsSection>

      <Text className="text-center text-xs text-muted-foreground">
        {t('settings.version', { version: appVersionLabel() })}
      </Text>
    </ScrollView>
  );
}
