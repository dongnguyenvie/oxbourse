import { AnalyticsEvent, EntitlementStatus, SubscriptionTier } from '@repo/core';
import { useRouter } from 'expo-router';
import { Crown, X } from 'lucide-react-native';
import { useEffect, useState } from 'react';
import { ActivityIndicator, Pressable, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { Separator } from '@/shared/ui/separator';
import { Text } from '@/shared/ui/text';
import { openLegal } from '@/features/auth';
import { SettingsRow, SettingsSection } from '@/features/settings';
import { LoadError } from '@/shared/components/load-error';
import { errorMessage } from '@/core/api';
import { track } from '@/core/observability';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { COLORS } from '@/shared/theme/colors';
import { formatDate } from '@/shared/utils/format-date';
import { purchaseStore, usePurchaseState } from '../purchase-store';
import { useMySubscription } from '../hooks/use-my-subscription';
import { usePaywall } from '../hooks/use-paywall';

/**
 * The store paywall sample (modal): the member's entitlement (SUB-4), the PREMIUM periods to buy
 * (SUB-5, SUB-6), restore (SUB-10) and the store's manage page. A premium member sees the plan
 * and Manage instead of the periods.
 */
export function PaywallScreen() {
  const { t } = useTranslation();
  const router = useRouter();
  const colors = useThemeColors();
  const { options, status, error, reload: reloadProducts, buy } = usePaywall();
  const purchase = usePurchaseState();
  const mine = useMySubscription();
  const [selected, setSelected] = useState<string | null>(null);
  const [restoreNote, setRestoreNote] = useState<string | null>(null);

  useEffect(() => {
    purchaseStore.reset();
    track(AnalyticsEvent.PAYWALL_VIEWED, { entry_point: 'settings' });
  }, []);

  // After a verified purchase, load the entitlement the API now holds.
  const reloadMine = mine.reload;
  useEffect(() => {
    if (purchase.status === 'success') void reloadMine();
  }, [purchase.status, reloadMine]);

  const subscription = mine.subscription;
  const premium = !!subscription && subscription.plan !== SubscriptionTier.FREE;
  const current =
    options.find((o) => o.productId === selected) ?? options.find((o) => o.bestValue) ?? options[0];
  const busy = purchase.status === 'purchasing' || purchase.status === 'verifying';

  async function onRestore() {
    const result = await mine.restore();
    setRestoreNote(
      result.ok ? t(`subscriptions.restore.${result.value}`) : errorMessage(t, 'subscriptions', result.error),
    );
  }

  let entitlement;
  if (mine.status === 'loading') entitlement = <ActivityIndicator color={colors.primary} />;
  else if (!subscription) {
    entitlement = (
      <LoadError
        title={t('subscriptions.settings.error')}
        error={mine.error}
        ns="subscriptions"
        onRetry={() => void mine.reload()}
      />
    );
  } else {
    entitlement = (
      <SettingsSection title={t('subscriptions.settings.current')}>
        <SettingsRow
          label={t('subscriptions.settings.plan')}
          value={t(`subscriptions.plans.${subscription.plan}`)}
        />
        {premium ? (
          <>
            <Separator />
            <SettingsRow
              label={
                subscription.isTrial
                  ? t('subscriptions.settings.trialEndsOn')
                  : subscription.willRenew
                    ? t('subscriptions.settings.renews')
                    : t('subscriptions.settings.ends')
              }
              value={subscription.expiresAt ? formatDate(subscription.expiresAt) : null}
            />
            {subscription.store ? (
              <>
                <Separator />
                <SettingsRow
                  label={t('subscriptions.settings.store')}
                  value={t(`subscriptions.stores.${subscription.store}`)}
                />
              </>
            ) : null}
          </>
        ) : null}
        {subscription.status === EntitlementStatus.GRACE ? (
          <Text className="py-3 text-sm font-semibold">{t('subscriptions.settings.paymentIssue')}</Text>
        ) : null}
      </SettingsSection>
    );
  }

  return (
    <SafeAreaView className="flex-1 bg-background">
      <View className="flex-row justify-end px-4 pt-2">
        <Pressable
          onPress={() => router.back()}
          hitSlop={12}
          aria-label={t('common.close')}
          className="size-9 items-center justify-center"
        >
          <X size={24} color={colors.primary} />
        </Pressable>
      </View>
      <ScrollView contentContainerClassName="gap-5 px-6 pb-6">
        <View className="items-center gap-3">
          <Crown size={40} color={colors.primary} />
          <Text className="text-center font-display text-3xl">{t('subscriptions.title')}</Text>
          <Text className="text-center text-muted-foreground">{t('subscriptions.body')}</Text>
        </View>

        {entitlement}

        {premium && subscription?.store ? (
          <Button variant="outline" onPress={() => void mine.manage()}>
            <Text>{t('subscriptions.settings.manage')}</Text>
          </Button>
        ) : null}

        {!premium && mine.status !== 'loading' ? (
          <>
            {status === 'loading' ? <ActivityIndicator color={colors.primary} /> : null}
            {status === 'error' ? (
              <LoadError
                title={t('subscriptions.pricesUnavailable')}
                error={error}
                ns="subscriptions"
                onRetry={() => void reloadProducts()}
              />
            ) : null}
            <View className="gap-3" role="radiogroup">
              {options.map((o) => {
                const active = o.productId === current?.productId;
                return (
                  <Pressable
                    key={o.productId}
                    role="radio"
                    aria-checked={active}
                    onPress={() => setSelected(o.productId)}
                    className={`flex-row items-center gap-3 rounded-lg border-2 bg-card p-4 ${active ? 'border-primary' : 'border-border'}`}
                  >
                    <View className="flex-1 gap-0.5">
                      <Text className="font-semibold">
                        {t('subscriptions.period', { count: o.periodMonths })}
                      </Text>
                      {o.perMonth ? (
                        <Text className="text-sm text-muted-foreground">
                          {t('subscriptions.perMonth', { price: o.perMonth })}
                        </Text>
                      ) : null}
                    </View>
                    {o.bestValue ? (
                      <View className="rounded-full bg-gold px-2 py-0.5">
                        <Text className="text-xs font-extrabold text-ink">
                          {t('subscriptions.bestValue')}
                        </Text>
                      </View>
                    ) : null}
                    <Text className="font-bold">{o.price}</Text>
                  </Pressable>
                );
              })}
            </View>

            {purchase.notice ? (
              <Text
                className={`text-center text-sm ${purchase.notice.kind === 'error' ? 'text-danger' : 'text-muted-foreground'}`}
              >
                {t(`subscriptions.notice.${purchase.notice.key}`)}
              </Text>
            ) : null}

            <Button
              variant="primary"
              size="lg"
              disabled={!current || busy}
              onPress={() => current && void buy(current)}
            >
              {busy ? (
                <ActivityIndicator color={COLORS.white} />
              ) : (
                <Text>
                  {current?.trial
                    ? t('subscriptions.trial.subscribe', {
                        count: current.trial.count,
                        unit: t(`subscriptions.trial.unit_${current.trial.unit}`, {
                          count: current.trial.count,
                        }),
                      })
                    : t('subscriptions.subscribe')}
                </Text>
              )}
            </Button>
          </>
        ) : null}

        <Button variant="ghost" disabled={mine.pending || busy} onPress={() => void onRestore()}>
          <Text>{t('subscriptions.restore.action')}</Text>
        </Button>
        {restoreNote ? (
          <Text className="text-center text-sm text-muted-foreground">{restoreNote}</Text>
        ) : null}

        <Text className="text-center text-xs text-muted-foreground">{t('subscriptions.disclosure')}</Text>
        <View className="flex-row justify-center gap-6">
          <Pressable onPress={() => void openLegal('terms')} hitSlop={8}>
            <Text className="text-xs text-primary underline">{t('subscriptions.terms')}</Text>
          </Pressable>
          <Pressable onPress={() => void openLegal('privacy')} hitSlop={8}>
            <Text className="text-xs text-primary underline">{t('subscriptions.privacy')}</Text>
          </Pressable>
        </View>
      </ScrollView>
    </SafeAreaView>
  );
}
