<script setup lang="ts">
import { useAdminFormat } from '~/features/admin';
import type { AdminCampaignRow } from '~/features/admin-campaigns';
import { Card, CardContent } from '~/shared/ui/card';

/** Delivery counts of a scheduled, sending or sent campaign (MKT-19). */
defineProps<{ campaign: AdminCampaignRow }>();

const { formatDateTime } = useAdminFormat();
</script>

<template>
  <Card>
    <CardContent class="grid grid-cols-2 gap-4 sm:grid-cols-4 lg:grid-cols-7">
      <div>
        <p class="text-xs text-muted-foreground">{{ $t('admin.campaigns.columns.scheduledAt') }}</p>
        <p class="font-medium">{{ formatDateTime(campaign.scheduledAt) }}</p>
      </div>
      <div v-for="key in ['recipients', 'queued', 'sent', 'skipped', 'failed'] as const" :key="key">
        <p class="text-xs text-muted-foreground">{{ $t(`admin.campaigns.stats.${key}`) }}</p>
        <p class="text-lg font-semibold tabular-nums">{{ campaign.stats[key] }}</p>
      </div>
      <div>
        <p class="text-xs text-muted-foreground">{{ $t('admin.campaigns.stats.opened') }}</p>
        <p class="text-lg font-semibold tabular-nums">
          {{ campaign.stats.sent ? campaign.stats.opened : '—' }}
        </p>
      </div>
    </CardContent>
  </Card>
</template>
