<script setup lang="ts">
import { MemberStatus } from '@repo/core';
import { MEMBER_STATUSES } from '~/features/admin-users';
import { computed } from 'vue';
import SharedSearchInput from '~/shared/components/search-input.vue';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { parseEnum } from '~/shared/utils/parse-enum';

/** Search box and status select (ADM-8..10). */
const query = defineModel<string>('query', { required: true });
const statusFilter = defineModel<MemberStatus | null>('status', { required: true });

const ALL = 'all';
const status = computed({
  get: () => statusFilter.value ?? ALL,
  set: (value: string) => (statusFilter.value = parseEnum(value, MemberStatus)),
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
  </div>
</template>
