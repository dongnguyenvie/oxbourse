<script setup lang="ts">
import { MemberStatus, SubscriptionTier } from '@repo/core';
import { MEMBER_STATUSES } from '~/features/admin-users';
import { computed } from 'vue';
import SharedSearchInput from '~/shared/components/search-input.vue';
import { Checkbox } from '~/shared/ui/checkbox';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { parseEnum } from '~/shared/utils/parse-enum';

/** Search box, status and tier selects, open-report and flagged checkboxes (ADM-8..10). */
const query = defineModel<string>('query', { required: true });
const statusFilter = defineModel<MemberStatus | null>('status', { required: true });
const tierFilter = defineModel<SubscriptionTier | null>('tier', { required: true });
const hasOpenReport = defineModel<boolean>('hasOpenReport', { required: true });
const flagged = defineModel<boolean>('flagged', { required: true });

const ALL = 'all';
const status = computed({
  get: () => statusFilter.value ?? ALL,
  set: (value: string) => (statusFilter.value = parseEnum(value, MemberStatus)),
});
const tier = computed({
  get: () => tierFilter.value ?? ALL,
  set: (value: string) => (tierFilter.value = parseEnum(value, SubscriptionTier)),
});
</script>

<template>
  <div class="flex flex-wrap items-center gap-3">
    <SharedSearchInput
      v-model="query"
      class="w-full max-w-sm"
      :placeholder="$t('admin.users.searchPlaceholder')"
      :ariaLabel="$t('admin.users.searchPlaceholder')"
    />
    <Select v-model="status">
      <SelectTrigger class="w-44" :aria-label="$t('admin.users.columns.status')"
        ><SelectValue
      /></SelectTrigger>
      <SelectContent>
        <SelectItem :value="ALL">{{ $t('admin.users.allStatuses') }}</SelectItem>
        <SelectItem v-for="value in MEMBER_STATUSES" :key="value" :value="value">
          {{ $t(`admin.memberStatus.${value}`) }}
        </SelectItem>
      </SelectContent>
    </Select>
    <Select v-model="tier">
      <SelectTrigger class="w-36" :aria-label="$t('admin.users.tier')"><SelectValue /></SelectTrigger>
      <SelectContent>
        <SelectItem :value="ALL">{{ $t('admin.users.allTiers') }}</SelectItem>
        <SelectItem v-for="value in Object.values(SubscriptionTier)" :key="value" :value="value">
          {{ $t(`admin.tier.${value}`) }}
        </SelectItem>
      </SelectContent>
    </Select>
    <label class="flex items-center gap-2 text-sm">
      <Checkbox v-model="hasOpenReport" />
      {{ $t('admin.users.openReport') }}
    </label>
    <label class="flex items-center gap-2 text-sm">
      <Checkbox v-model="flagged" />
      {{ $t('admin.users.flagged') }}
    </label>
  </div>
</template>
