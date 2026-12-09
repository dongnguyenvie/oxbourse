<script setup lang="ts">
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Switch } from '~/shared/ui/switch';
import { Textarea } from '~/shared/ui/textarea';

const enabled = defineModel<boolean>('enabled', { required: true });
const messageEn = defineModel<string>('messageEn', { required: true });
const messageVi = defineModel<string>('messageVi', { required: true });
const endsAt = defineModel<string>('endsAt', { required: true });
</script>

<template>
  <Card>
    <CardHeader>
      <CardTitle>{{ $t('admin.config.maintenance.title') }}</CardTitle>
      <CardDescription>{{ $t('admin.config.maintenance.hint') }}</CardDescription>
    </CardHeader>
    <CardContent class="space-y-4">
      <label class="flex items-center gap-3 text-sm font-medium">
        <Switch v-model="enabled" />
        {{ enabled ? $t('admin.config.maintenance.on') : $t('admin.config.maintenance.off') }}
      </label>
      <div class="grid gap-4 sm:grid-cols-2">
        <div class="space-y-2">
          <Label for="maintenance-en">{{ $t('admin.config.maintenance.messageEn') }}</Label>
          <Textarea id="maintenance-en" v-model="messageEn" rows="3" maxlength="1000" />
        </div>
        <div class="space-y-2">
          <Label for="maintenance-vi">{{ $t('admin.config.maintenance.messageVi') }}</Label>
          <Textarea id="maintenance-vi" v-model="messageVi" rows="3" maxlength="1000" />
        </div>
      </div>
      <div class="max-w-xs space-y-2">
        <Label for="maintenance-ends">{{ $t('admin.config.maintenance.endsAt') }}</Label>
        <Input id="maintenance-ends" v-model="endsAt" type="datetime-local" />
        <p class="text-sm text-muted-foreground">{{ $t('admin.config.maintenance.endsAtHint') }}</p>
      </div>
    </CardContent>
  </Card>
</template>
