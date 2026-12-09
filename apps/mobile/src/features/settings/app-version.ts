import { appBuild, appVersion } from '@/core/app-info';

/** "1.2.0 (34)": store version and build number, shown at the bottom of Settings. */
export function appVersionLabel(): string {
  return appBuild ? `${appVersion} (${appBuild})` : appVersion;
}
