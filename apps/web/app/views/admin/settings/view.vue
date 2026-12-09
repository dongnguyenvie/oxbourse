<script setup lang="ts">
import type { AdminUpdateAppConfigRequest } from '~/core/api/__generated__/admin/models';
import MaintenanceCard from './maintenance-card.vue';
import PlatformCard from './platform-card.vue';
import { useAdminErrorMessage, useAdminFormat, AdminConfirmDialog } from '~/features/admin';
import { raisesMinimum, SEMVER_PATTERN, useAdminAppConfig, type AppConfig } from '~/features/admin-config';
import { computed, onMounted, reactive, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Button } from '~/shared/ui/button';

/**
 * App config (APP-21..28, ADM-30, `app_config:write`): min / latest version
 * and store URL per platform, maintenance switch with EN / VI messages and an
 * end time. Turning maintenance on or raising a minimum asks first.
 */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();
const { config, loading, saving, failure, refresh, save } = useAdminAppConfig();

useHead({ title: () => t('admin.config.title') });

const PLATFORMS = ['Ios', 'Android'] as const;
type Platform = (typeof PLATFORMS)[number];

const form = reactive({
  minVersionIos: '',
  minVersionAndroid: '',
  latestVersionIos: '',
  latestVersionAndroid: '',
  storeUrlIos: '',
  storeUrlAndroid: '',
  maintenanceEnabled: false,
  maintenanceMessageEn: '',
  maintenanceMessageVi: '',
  maintenanceEndsAt: '',
});

/** `<input type="datetime-local">` speaks local time without a zone. */
function toLocalInput(iso: string | null | undefined): string {
  if (!iso) return '';
  const date = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function fill(value: AppConfig) {
  Object.assign(form, {
    minVersionIos: value.minVersionIos ?? '',
    minVersionAndroid: value.minVersionAndroid ?? '',
    latestVersionIos: value.latestVersionIos ?? '',
    latestVersionAndroid: value.latestVersionAndroid ?? '',
    storeUrlIos: value.storeUrlIos ?? '',
    storeUrlAndroid: value.storeUrlAndroid ?? '',
    maintenanceEnabled: value.maintenance.enabled,
    maintenanceMessageEn: value.maintenance.messageEn ?? '',
    maintenanceMessageVi: value.maintenance.messageVi ?? '',
    maintenanceEndsAt: toLocalInput(value.maintenance.endsAt),
  });
}

onMounted(async () => {
  await refresh();
  if (config.value) fill(config.value);
});

const blank = (value: string) => value.trim() || null;

const versionError = (value: string) =>
  value.trim() && !SEMVER_PATTERN.test(value.trim()) ? t('admin.config.versionFormat') : null;
const urlError = (value: string) =>
  value.trim() && !/^https?:\/\/\S+$/i.test(value.trim()) ? t('admin.config.urlFormat') : null;
const latestBelowMin = (platform: Platform) => {
  const min = form[`minVersion${platform}`].trim();
  const latest = form[`latestVersion${platform}`].trim();
  if (!SEMVER_PATTERN.test(min) || !SEMVER_PATTERN.test(latest)) return null;
  return raisesMinimum(latest, min) ? t('admin.config.latestBelowMin') : null;
};

const invalid = computed(() =>
  PLATFORMS.some(
    (p) =>
      versionError(form[`minVersion${p}`]) ||
      versionError(form[`latestVersion${p}`]) ||
      urlError(form[`storeUrl${p}`]) ||
      latestBelowMin(p),
  ),
);

function input(): AdminUpdateAppConfigRequest {
  return {
    minVersionIos: blank(form.minVersionIos),
    minVersionAndroid: blank(form.minVersionAndroid),
    latestVersionIos: blank(form.latestVersionIos),
    latestVersionAndroid: blank(form.latestVersionAndroid),
    storeUrlIos: blank(form.storeUrlIos),
    storeUrlAndroid: blank(form.storeUrlAndroid),
    maintenanceEnabled: form.maintenanceEnabled,
    maintenanceMessageEn: blank(form.maintenanceMessageEn),
    maintenanceMessageVi: blank(form.maintenanceMessageVi),
    maintenanceEndsAt: form.maintenanceEndsAt ? new Date(form.maintenanceEndsAt).toISOString() : null,
  };
}

/** What the confirm step spells out (ADM-30); empty when the save needs no confirmation. */
function effects(next: AdminUpdateAppConfigRequest): string[] {
  const before = config.value;
  const lines: string[] = [];
  if (next.maintenanceEnabled && !before?.maintenance.enabled)
    lines.push(t('admin.config.confirm.maintenance'));
  for (const platform of PLATFORMS) {
    const after = next[`minVersion${platform}`] ?? null;
    if (raisesMinimum(before?.[`minVersion${platform}`], after)) {
      lines.push(
        t('admin.config.confirm.minVersion', {
          platform: t(`admin.config.platform.${platform}`),
          version: after,
        }),
      );
    }
  }
  return lines;
}

const pendingEffects = ref<string[] | null>(null);
const confirmOpen = computed({
  get: () => pendingEffects.value !== null,
  set: (value: boolean) => {
    if (!value) pendingEffects.value = null;
  },
});

async function submit() {
  if (invalid.value) return;
  const lines = effects(input());
  if (lines.length) {
    pendingEffects.value = lines;
    return;
  }
  await commit();
}

async function commit() {
  const failed = await save(input());
  pendingEffects.value = null;
  if (!failed && config.value) {
    fill(config.value);
    pushAlert(t('admin.config.saved'), { status: 'success' });
  }
}
</script>

<template>
  <section class="w-full max-w-4xl space-y-4">
    <div class="flex flex-wrap items-baseline justify-between gap-2">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.config.title') }}</h1>
      <p v-if="config" class="text-sm text-muted-foreground">
        {{ $t('admin.config.updatedAt', { date: formatDateTime(config.updatedAt) }) }}
      </p>
    </div>

    <Alert v-if="failure" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <SharedSpinner v-if="loading" pane />

    <form v-else-if="config" class="space-y-4" @submit.prevent="submit">
      <PlatformCard
        v-for="platform in PLATFORMS"
        :key="platform"
        v-model:min-version="form[`minVersion${platform}`]"
        v-model:latest-version="form[`latestVersion${platform}`]"
        v-model:store-url="form[`storeUrl${platform}`]"
        :platform="platform"
        :min-error="versionError(form[`minVersion${platform}`])"
        :latest-error="versionError(form[`latestVersion${platform}`]) ?? latestBelowMin(platform)"
        :url-error="urlError(form[`storeUrl${platform}`])"
      />

      <MaintenanceCard
        v-model:enabled="form.maintenanceEnabled"
        v-model:message-en="form.maintenanceMessageEn"
        v-model:message-vi="form.maintenanceMessageVi"
        v-model:ends-at="form.maintenanceEndsAt"
      />

      <div class="flex justify-end gap-2">
        <Button type="button" variant="outline" :disabled="saving" @click="fill(config)">{{
          $t('admin.config.reset')
        }}</Button>
        <Button type="submit" :disabled="saving || invalid">
          <SharedSpinner v-if="saving" /> {{ $t('admin.config.save') }}
        </Button>
      </div>
    </form>

    <AdminConfirmDialog
      v-model:open="confirmOpen"
      :title="$t('admin.config.confirm.title')"
      :body="pendingEffects?.join(' ') ?? ''"
      :confirm-label="$t('admin.config.confirm.button')"
      destructive
      :busy="saving"
      @confirm="commit"
    />
  </section>
</template>
