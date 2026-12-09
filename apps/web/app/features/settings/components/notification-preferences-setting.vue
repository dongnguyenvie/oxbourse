<script setup lang="ts">
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import {
  useNotificationPreferences,
  type NotificationPreferenceKey as Key,
} from '../composables/use-notification-preferences';
import { onMounted } from 'vue';
import { pushAlert } from '~/core/shell/alerts-store';
import { Switch } from '~/shared/ui/switch';

const KEYS: Key[] = ['newMessage'];

/** NTF-13, NTF-26: per-type push toggles for the member's phones, saved at once and switched back if the save fails. */
const settingsError = useErrorMessage('settings');
const { preferences, loaded, saving, refresh, choose: save } = useNotificationPreferences();

onMounted(refresh);

async function choose(key: Key, value: boolean) {
  const failure = await save(key, value);
  if (failure) pushAlert(settingsError(failure), { status: 'error' });
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <label v-for="key in KEYS" :key="key" class="flex items-center justify-between gap-4">
      <span class="min-w-0">
        <span class="block font-medium">{{ $t(`settings.notifications.types.${key}.title`) }}</span>
        <span class="block text-sm text-muted-foreground">{{
          $t(`settings.notifications.types.${key}.body`)
        }}</span>
      </span>
      <Switch
        :model-value="preferences[key]"
        :disabled="!loaded || saving === key"
        @update:model-value="(value: boolean) => choose(key, value)"
      />
    </label>
    <p class="text-sm text-muted-foreground">{{ $t('settings.notifications.hint') }}</p>
  </div>
</template>
