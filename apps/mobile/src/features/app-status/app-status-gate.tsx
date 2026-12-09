import { useCallback, useEffect, useRef, useState } from 'react';
import { AppState, StyleSheet, View } from 'react-native';
import { sessionStore } from '@/core/session';
import { attempt, onGlobalError } from '@/core/api';
import { appStatus } from '@/core/api/__generated__/appconfig/appconfig';
import { appStatusStore, useAppStatus, type Maintenance } from './app-status-store';
import { MaintenanceScreen } from './screens/maintenance-screen';
import { SoftUpdateBanner } from './components/soft-update-banner';
import { UpdateRequiredScreen } from './screens/update-required-screen';
import { appVersion as version, platform } from '@/core/app-info';
import { reportError } from '@/core/observability';

/** APP-21: re-check on foreground once the last check is this old. */
const FOREGROUND_RECHECK_MS = 15 * 60 * 1000;
/** APP-25: the maintenance screen polls this often. */
const MAINTENANCE_POLL_MS = 30 * 1000;

/**
 * Force update, maintenance and soft-update banner (APP-21..27). Mount once in the root layout,
 * inside the API provider and above everything else: the blockers cover the whole app.
 * Also routes `CONSENT_REQUIRED` from any request to the consent screen (APP-11).
 */
export function AppStatusGate() {
  const inFlight = useRef<Promise<void> | null>(null);
  const [retrying, setRetrying] = useState(false);
  const { forceUpdate, softUpdate, softUpdateDismissed, storeUrl, maintenance } = useAppStatus();

  // Fail-open (APP-27): a network error keeps the last values.
  const check = useCallback(() => {
    inFlight.current ??= attempt(() => appStatus({ platform, version }))
      .then((result) => {
        if (!result.ok) return;
        const { maintenance: m, ...status } = result.value;
        appStatusStore.apply({
          ...status,
          storeUrl: status.storeUrl ?? null,
          maintenance: m.enabled
            ? { messageEn: m.messageEn, messageVi: m.messageVi, endsAt: m.endsAt }
            : null,
        });
      })
      .finally(() => {
        inFlight.current = null;
      });
    return inFlight.current;
  }, [version]);

  useEffect(() => {
    void appStatusStore.restore(version).then(check);
  }, [check, version]);

  useEffect(() => {
    const sub = AppState.addEventListener('change', (next) => {
      if (next !== 'active') return;
      const { checkedAt } = appStatusStore.get();
      if (checkedAt === null || Date.now() - checkedAt >= FOREGROUND_RECHECK_MS) void check();
    });
    return () => sub.remove();
  }, [check]);

  useEffect(
    () =>
      onGlobalError((error) => {
        if (error.code === 'UPGRADE_REQUIRED') {
          appStatusStore.requireUpdate();
          void check();
        } else if (error.code === 'MAINTENANCE') {
          appStatusStore.enterMaintenance(error as Partial<Maintenance> as Maintenance);
        } else if (sessionStore.get().status === 'signedIn') {
          void sessionStore.updateMember({ needsConsent: true });
        }
      }),
    [check],
  );

  const blockedByMaintenance = !forceUpdate && maintenance !== null;
  useEffect(() => {
    if (!blockedByMaintenance) return;
    const timer = setInterval(() => void check(), MAINTENANCE_POLL_MS);
    return () => clearInterval(timer);
  }, [blockedByMaintenance, check]);

  async function retry() {
    setRetrying(true);
    await check().catch((e) => reportError(e, 'appStatus.check'));
    setRetrying(false);
  }

  if (forceUpdate || maintenance) {
    return (
      <View style={StyleSheet.absoluteFill}>
        {forceUpdate ? (
          <UpdateRequiredScreen storeUrl={storeUrl} />
        ) : (
          <MaintenanceScreen maintenance={maintenance!} retrying={retrying} onRetry={retry} />
        )}
      </View>
    );
  }
  if (softUpdate && !softUpdateDismissed) {
    return (
      <SoftUpdateBanner storeUrl={storeUrl} onDismiss={() => appStatusStore.dismissSoftUpdate(version)} />
    );
  }
  return null;
}
