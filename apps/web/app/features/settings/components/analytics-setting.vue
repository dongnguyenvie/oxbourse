<script setup lang="ts">
import { hasAnalyticsConsent, setAnalyticsConsent } from '~/core/analytics/analytics';
import { onMounted, ref } from 'vue';
import { Switch } from '~/shared/ui/switch';

/** ENG-11: the "Help improve the app" switch; the choice lives in this browser. */
const granted = ref(false);

onMounted(() => {
  granted.value = hasAnalyticsConsent();
});

function choose(value: boolean) {
  granted.value = value;
  setAnalyticsConsent(value);
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <label class="flex items-center justify-between gap-4">
      <span class="font-medium">{{ $t('settings.analytics.label') }}</span>
      <Switch :model-value="granted" @update:model-value="(value: boolean) => choose(value)" />
    </label>
    <p class="text-sm text-muted-foreground">{{ $t('settings.analytics.explanation') }}</p>
  </div>
</template>
