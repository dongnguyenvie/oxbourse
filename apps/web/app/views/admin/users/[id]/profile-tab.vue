<script setup lang="ts">
import { useAdminFormat } from '~/features/admin';
import type { AdminUserDetail } from '~/features/admin-users';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';

/** Account, profile and activity counts of one member (ADM-17). */
defineProps<{ user: AdminUserDetail }>();

const { formatDate, formatDateTime, formatEnum, formatLanguage } = useAdminFormat();
</script>

<template>
  <div class="grid gap-4 lg:grid-cols-2">
    <Card>
      <CardHeader
        ><CardTitle class="text-base">{{ $t('admin.detail.account') }}</CardTitle></CardHeader
      >
      <CardContent>
        <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-2 text-sm">
          <dt class="text-muted-foreground">{{ $t('admin.detail.email') }}</dt>
          <dd>{{ user.account.email ?? $t('admin.detail.hidden') }}</dd>
          <dt class="text-muted-foreground">{{ $t('admin.detail.signInMethods') }}</dt>
          <dd>
            {{
              user.account.signInMethods
                .map((method) => formatEnum('settings.methods.providers', method.provider))
                .join(', ') || '—'
            }}
          </dd>
          <dt class="text-muted-foreground">{{ $t('admin.detail.joined') }}</dt>
          <dd>{{ formatDateTime(user.account.createdAt) }}</dd>
          <dt class="text-muted-foreground">{{ $t('admin.detail.lastActive') }}</dt>
          <dd>{{ formatDateTime(user.account.lastActiveAt) }}</dd>
          <template v-if="user.account.deletedAt">
            <dt class="text-muted-foreground">{{ $t('admin.detail.deletedAt') }}</dt>
            <dd>
              {{ formatDateTime(user.account.deletedAt) }} ·
              {{ $t('admin.detail.purgeAfter', { date: formatDate(user.account.purgeAfter) }) }}
            </dd>
          </template>
          <dt class="text-muted-foreground">{{ $t('admin.detail.onBanList') }}</dt>
          <dd>{{ $t(user.onBanList ? 'admin.detail.yes' : 'admin.detail.no') }}</dd>
          <dt class="text-muted-foreground">{{ $t('admin.detail.subscription') }}</dt>
          <dd>
            {{ formatEnum('admin.tier', user.subscription.tier) }}
            <span v-if="user.subscription.expiresAt" class="text-muted-foreground">
              · {{ $t('admin.detail.expires', { date: formatDate(user.subscription.expiresAt) }) }}
            </span>
          </dd>
        </dl>
      </CardContent>
    </Card>

    <Card>
      <CardHeader
        ><CardTitle class="text-base">{{ $t('admin.detail.profile') }}</CardTitle></CardHeader
      >
      <CardContent>
        <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-2 text-sm">
          <dt class="text-muted-foreground">{{ $t('admin.detail.locale') }}</dt>
          <dd>{{ formatLanguage(user.profile.locale) }}</dd>
        </dl>
      </CardContent>
    </Card>

    <Card class="lg:col-span-2">
      <CardHeader
        ><CardTitle class="text-base">{{ $t('admin.detail.activity') }}</CardTitle></CardHeader
      >
      <CardContent>
        <dl class="grid grid-cols-2 gap-4 text-sm sm:grid-cols-4">
          <div v-for="(value, key) in user.counts" :key="key" class="rounded-md border p-3">
            <dt class="text-muted-foreground">{{ $t(`admin.detail.counts.${key}`) }}</dt>
            <dd class="text-xl font-semibold tabular-nums">{{ value }}</dd>
          </div>
        </dl>
      </CardContent>
    </Card>
  </div>
</template>
