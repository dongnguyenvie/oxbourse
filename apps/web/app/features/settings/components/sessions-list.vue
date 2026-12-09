<script setup lang="ts">
import { Laptop, Smartphone } from 'lucide-vue-next';
import { DevicePlatform } from '@repo/core';
import type { AccountSettingsState } from '../composables/use-account-settings';
import { computed } from 'vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';

/** ACC-35: active sessions with device, platform and last use; any but this one can be ended. */
const props = defineProps<{ state: AccountSettingsState }>();

const fmt = useFormat();
const sessions = computed(() =>
  [...(props.state.account.value?.sessions ?? [])].sort(
    (a, b) => Number(b.isCurrent) - Number(a.isCurrent) || b.lastUsedAt.localeCompare(a.lastUsedAt),
  ),
);
</script>

<template>
  <ul class="flex flex-col divide-y divide-border rounded-lg border border-border">
    <li v-for="session in sessions" :key="session.id" class="flex items-center justify-between gap-3 p-3">
      <div class="flex min-w-0 items-center gap-3">
        <component
          :is="session.platform === DevicePlatform.WEB ? Laptop : Smartphone"
          class="size-5 shrink-0 text-muted-foreground"
        />
        <div class="min-w-0">
          <p class="truncate text-sm font-medium">
            {{ session.deviceName || $t(`settings.sessions.platforms.${session.platform}`) }}
          </p>
          <p class="text-xs text-muted-foreground">
            {{ $t(`settings.sessions.platforms.${session.platform}`) }} ·
            {{
              session.isCurrent
                ? $t('settings.sessions.thisDevice')
                : $t('settings.sessions.lastUsed', { date: fmt.dateTime(session.lastUsedAt) })
            }}
          </p>
        </div>
      </div>
      <Button v-if="!session.isCurrent" variant="ghost" size="sm" @click="state.revokeSession(session.id)">
        {{ $t('settings.sessions.signOut') }}
      </Button>
    </li>
  </ul>
</template>
