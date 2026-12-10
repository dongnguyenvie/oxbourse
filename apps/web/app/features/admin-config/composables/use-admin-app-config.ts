import {
  adminAppConfig,
  adminUpdateAppConfig,
} from '~/core/api/__generated__/admin/admin-appconfig/admin-appconfig';
import type {
  AdminUpdateAppConfigRequest,
  AppConfig as ApiAppConfig,
} from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

export type AppConfig = ApiAppConfig;

/** Min / latest versions, store URLs and maintenance (APP-21..28, `app_config:write`). */
export function useAdminAppConfig() {
  const config = ref<AppConfig | null>(null);
  const loading = ref(true);
  const saving = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    const result = await adminCall(() => adminAppConfig());
    loading.value = false;
    failure.value = result.failure;
    if (!result.failure) config.value = result.data.appConfig;
  }

  async function save(input: AdminUpdateAppConfigRequest): Promise<ApiFailure | null> {
    saving.value = true;
    const result = await adminCall(() => adminUpdateAppConfig(input));
    saving.value = false;
    failure.value = result.failure;
    if (!result.failure) config.value = result.data.appConfig;
    return result.failure;
  }

  return { config, loading, saving, failure, refresh, save };
}
