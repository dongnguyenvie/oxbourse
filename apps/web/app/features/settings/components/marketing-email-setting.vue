<script setup lang="ts">
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useMarketingEmail } from '../composables/use-marketing-email';
import { onMounted } from 'vue';
import { pushAlert } from '~/core/shell/alerts-store';
import { Switch } from '~/shared/ui/switch';

/** MKT-4: the marketing email switch, saved at once and switched back if the save fails. */
const settingsError = useErrorMessage('settings');
const { optIn, loaded, saving, refresh, choose: save } = useMarketingEmail();

onMounted(refresh);

async function choose(value: boolean) {
  const failure = await save(value);
  if (failure) pushAlert(settingsError(failure), { status: 'error' });
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <label class="flex items-center justify-between gap-4">
      <span class="font-medium">{{ $t('settings.marketingEmail.label') }}</span>
      <Switch
        :model-value="optIn"
        :disabled="!loaded || saving"
        @update:model-value="(value: boolean) => choose(value)"
      />
    </label>
    <p class="text-sm text-muted-foreground">{{ $t('settings.marketingEmail.consent') }}</p>
  </div>
</template>
