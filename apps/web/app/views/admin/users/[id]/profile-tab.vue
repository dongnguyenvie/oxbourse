<script setup lang="ts">
import { useAdminFormat } from '~/features/admin';
import type { AdminUserDetail } from '~/features/admin-users';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';

/** Account, profile and activity counts of one member (admin.md Screens). */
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
  </div>
</template>
