<script setup lang="ts">
import SharedFormError from '~/shared/components/form-error.vue';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';

defineProps<{
  platform: 'Ios' | 'Android';
  minError: string | null;
  latestError: string | null;
  urlError: string | null;
}>();
const minVersion = defineModel<string>('minVersion', { required: true });
const latestVersion = defineModel<string>('latestVersion', { required: true });
const storeUrl = defineModel<string>('storeUrl', { required: true });
</script>

<template>
  <Card>
    <CardHeader>
      <CardTitle>{{ $t(`admin.config.platform.${platform}`) }}</CardTitle>
      <CardDescription>{{ $t('admin.config.versionsHint') }}</CardDescription>
    </CardHeader>
    <CardContent class="grid gap-4 sm:grid-cols-2">
      <div class="space-y-2">
        <Label :for="`min-${platform}`">{{ $t('admin.config.minVersion') }}</Label>
        <Input :id="`min-${platform}`" v-model="minVersion" placeholder="1.2.0" inputmode="decimal" />
        <SharedFormError :message="minError" />
      </div>
      <div class="space-y-2">
        <Label :for="`latest-${platform}`">{{ $t('admin.config.latestVersion') }}</Label>
        <Input :id="`latest-${platform}`" v-model="latestVersion" placeholder="1.3.0" inputmode="decimal" />
        <SharedFormError :message="latestError" />
      </div>
      <div class="space-y-2 sm:col-span-2">
        <Label :for="`store-${platform}`">{{ $t('admin.config.storeUrl') }}</Label>
        <Input
          :id="`store-${platform}`"
          v-model="storeUrl"
          type="url"
          :placeholder="$t('common.urlPlaceholder')"
        />
        <SharedFormError :message="urlError" />
      </div>
    </CardContent>
  </Card>
</template>
