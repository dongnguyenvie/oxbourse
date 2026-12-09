import { useEffect, useState } from 'react';
import { ActivityIndicator, ScrollView } from 'react-native';
import { useRouter } from 'expo-router';
import { useTranslation } from 'react-i18next';
import { AuthProvider } from '@repo/core';
import { useDialog } from '@/shared/components/confirm-dialog';
import { LoadError } from '@/shared/components/load-error';
import { Button } from '@/shared/ui/button';
import { Separator } from '@/shared/ui/separator';
import { Text } from '@/shared/ui/text';
import { isAppleAvailable, isFacebookAvailable } from '@/features/auth';
import { SettingsRow, SettingsSection } from '../components/settings-row';
import { useIdentities } from '../hooks/use-identities';
import { useSettingsMe } from '../hooks/use-settings-me';
import { errorMessage } from '@/core/api';
import { routes } from '@/core/navigation/routes';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

/** ACC-20..22: linked methods with unlink (one must remain), plus linking the missing Google / Apple / Facebook. */
export function SignInMethodsScreen() {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const router = useRouter();
  const { identities, loading, error: loadError, reload } = useSettingsMe();
  const { linkGoogle, linkApple, linkFacebook, unlink, pending } = useIdentities();
  const [apple, setApple] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const dialog = useDialog();

  useEffect(() => {
    void isAppleAvailable().then(setApple);
  }, []);

  const has = (provider: AuthProvider) => identities.some((i) => i.provider === provider);

  async function handle(result: Awaited<ReturnType<typeof unlink>>) {
    if (result && !result.ok) setError(errorMessage(t, ['settings', 'auth'], result.error));
  }

  async function confirmUnlink(id: string, provider: AuthProvider) {
    setError(null);
    if (identities.length <= 1) return setError(t('settings.errors.LAST_IDENTITY'));
    const ok = await dialog.confirm({
      title: t('settings.methods.unlinkTitle', { provider: t(`settings.methods.providers.${provider}`) }),
      body: t('settings.methods.unlinkBody'),
      confirmLabel: t('settings.methods.unlink'),
      destructive: true,
    });
    if (ok) await handle(await unlink(id));
  }

  if (loading) return <ActivityIndicator className="mt-10" color={colors.primary} />;
  if (loadError)
    return (
      <LoadError
        className="flex-1 bg-background"
        title={t('settings.methods.loadError')}
        error={loadError}
        ns={['settings', 'auth']}
        onRetry={reload}
      />
    );

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-6 p-5"
    >
      <SettingsSection title={t('settings.methods.linked')}>
        {identities.map((identity, index) => (
          <SettingsRowWithSeparator key={identity.id} first={index === 0}>
            <SettingsRow
              label={t(`settings.methods.providers.${identity.provider}`)}
              value={identity.provider === AuthProvider.PHONE ? identity.phone : identity.email}
              trailing={
                pending === identity.id ? (
                  <ActivityIndicator color={colors.primary} />
                ) : (
                  <Button
                    variant="ghost"
                    size="sm"
                    onPress={() => confirmUnlink(identity.id, identity.provider)}
                  >
                    <Text className="text-danger">{t('settings.methods.unlink')}</Text>
                  </Button>
                )
              }
            />
          </SettingsRowWithSeparator>
        ))}
      </SettingsSection>

      {!has(AuthProvider.EMAIL) ||
      !has(AuthProvider.PHONE) ||
      !has(AuthProvider.GOOGLE) ||
      (apple && !has(AuthProvider.APPLE)) ||
      (isFacebookAvailable() && !has(AuthProvider.FACEBOOK)) ? (
        <SettingsSection title={t('settings.methods.add')}>
          {!has(AuthProvider.EMAIL) ? (
            <SettingsRow
              label={t('settings.methods.addEmail')}
              onPress={() => router.push(routes.settingsEmail)}
            />
          ) : null}
          {!has(AuthProvider.PHONE) ? (
            <SettingsRow
              label={t('settings.methods.addPhone')}
              onPress={() => router.push(routes.settingsPhone)}
            />
          ) : null}
          {!has(AuthProvider.GOOGLE) ? (
            <SettingsRow
              label={t('settings.methods.addGoogle')}
              onPress={async () => {
                setError(null);
                await handle(await linkGoogle());
              }}
              trailing={pending === 'GOOGLE' ? <ActivityIndicator color={colors.primary} /> : undefined}
            />
          ) : null}
          {apple && !has(AuthProvider.APPLE) ? (
            <SettingsRow
              label={t('settings.methods.addApple')}
              onPress={async () => {
                setError(null);
                await handle(await linkApple());
              }}
              trailing={pending === 'APPLE' ? <ActivityIndicator color={colors.primary} /> : undefined}
            />
          ) : null}
          {isFacebookAvailable() && !has(AuthProvider.FACEBOOK) ? (
            <SettingsRow
              label={t('settings.methods.addFacebook')}
              onPress={async () => {
                setError(null);
                await handle(await linkFacebook());
              }}
              trailing={pending === 'FACEBOOK' ? <ActivityIndicator color={colors.primary} /> : undefined}
            />
          ) : null}
        </SettingsSection>
      ) : null}

      {error ? <Text className="text-center text-sm text-danger">{error}</Text> : null}
      <Text className="text-center text-xs text-muted-foreground">{t('settings.methods.hint')}</Text>
    </ScrollView>
  );
}

function SettingsRowWithSeparator({ first, children }: { first: boolean; children: React.ReactNode }) {
  return (
    <>
      {first ? null : <Separator />}
      {children}
    </>
  );
}
