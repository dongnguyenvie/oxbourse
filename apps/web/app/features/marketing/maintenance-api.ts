import { appStatus } from '~/core/api/__generated__/member/appconfig/appconfig';
import { DevicePlatform } from '@repo/core';

export interface MaintenanceState {
  enabled: boolean;
  messageEn?: string | null;
  messageVi?: string | null;
  endsAt?: string | null;
}

/**
 * Whether the API is in maintenance mode (APP-21, APP-25), asked as the web
 * platform. Fail-open (APP-27): an unreachable API is not maintenance, so a
 * network blip never locks the member app; maintenance is also caught on the next request.
 */
export async function fetchMaintenance(): Promise<MaintenanceState | null> {
  try {
    const { maintenance } = await appStatus({ platform: DevicePlatform.WEB, version: '0.0.0' });
    return maintenance.enabled ? maintenance : null;
  } catch {
    // Fails open: no maintenance page when the API cannot say.
    return null;
  }
}
