<script setup lang="ts">
import { Mail, Plus } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { useAdminCampaigns, STATUS_VARIANT } from '~/features/admin-campaigns';
import { onMounted } from 'vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Campaign list (admin.md ADM-34, notifications.md MKT-7..19): newest first with state and counts. */
const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();

useHead({ title: () => t('admin.campaigns.title') });

const { rows, nextCursor, loading, loadingMore, failure, refresh, loadMore } = useAdminCampaigns();
onMounted(refresh);
</script>

<template>
  <section class="w-full space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-extrabold">{{ $t('admin.campaigns.title') }}</h1>
      <Button as-child>
        <NuxtLink :to="ROUTES.admin.campaignDetail('new')"
          ><Plus class="size-4" />{{ $t('admin.campaigns.new') }}</NuxtLink
        >
      </Button>
    </div>

    <SharedSpinner v-if="loading" pane />
    <SharedLoadError
      v-else-if="failure && !rows.length"
      :message="errorMessage(failure) ?? undefined"
      @retry="refresh"
    />
    <SharedEmptyState v-else-if="!rows.length" :icon="Mail" :title="$t('admin.campaigns.empty')" />

    <Card v-else class="py-0">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>{{ $t('admin.campaigns.columns.name') }}</TableHead>
            <TableHead>{{ $t('admin.campaigns.columns.status') }}</TableHead>
            <TableHead>{{ $t('admin.campaigns.columns.segment') }}</TableHead>
            <TableHead>{{ $t('admin.campaigns.columns.scheduledAt') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.campaigns.stats.sent') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.campaigns.stats.skipped') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.campaigns.stats.failed') }}</TableHead>
            <TableHead class="text-right">{{ $t('admin.campaigns.stats.opened') }}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="campaign in rows" :key="campaign.id">
            <TableCell>
              <NuxtLink :to="ROUTES.admin.campaignDetail(campaign.id)" class="font-medium hover:underline">{{
                campaign.name
              }}</NuxtLink>
            </TableCell>
            <TableCell>
              <Badge v-bind="STATUS_VARIANT[campaign.status]">{{
                $t(`admin.campaigns.status.${campaign.status}`)
              }}</Badge>
            </TableCell>
            <TableCell>{{ $t(`admin.campaigns.segments.${campaign.segment}`) }}</TableCell>
            <TableCell class="whitespace-nowrap">{{ formatDateTime(campaign.scheduledAt) }}</TableCell>
            <TableCell class="text-right tabular-nums">{{ campaign.stats.sent }}</TableCell>
            <TableCell class="text-right tabular-nums">{{ campaign.stats.skipped }}</TableCell>
            <TableCell class="text-right tabular-nums">{{ campaign.stats.failed }}</TableCell>
            <TableCell class="text-right tabular-nums">{{
              campaign.stats.sent ? campaign.stats.opened : '—'
            }}</TableCell>
          </TableRow>
        </TableBody>
      </Table>
      <div v-if="nextCursor" class="flex justify-center border-t px-4 py-2">
        <Button variant="ghost" size="sm" :disabled="loadingMore" @click="loadMore">
          <SharedSpinner v-if="loadingMore" />
          {{ $t('admin.campaigns.loadMore') }}
        </Button>
      </div>
    </Card>
  </section>
</template>
