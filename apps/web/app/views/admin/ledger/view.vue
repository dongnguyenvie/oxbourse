<script setup lang="ts">
import { useHead, useI18n } from '#imports';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import AdjustmentsTab from './adjustments-tab.vue';
import MemberTab from './member-tab.vue';
import ReconciliationTab from './reconciliation-tab.vue';

/** Ledger (XAD-31): member balances and entries, reconciliation runs and drift (LED-50), four-eyes adjustments. */
const props = withDefaults(defineProps<{ member?: string }>(), { member: '' });

const { t } = useI18n();
useHead({ title: () => t('admin.ledger.title') });
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.ledger.title') }}</h1>
    <Tabs default-value="member" class="w-full">
      <TabsList>
        <TabsTrigger value="member">{{ $t('admin.ledger.tabs.member') }}</TabsTrigger>
        <TabsTrigger value="reconciliation">{{ $t('admin.ledger.tabs.reconciliation') }}</TabsTrigger>
        <TabsTrigger value="adjustments">{{ $t('admin.ledger.tabs.adjustments') }}</TabsTrigger>
      </TabsList>
      <TabsContent value="member"><MemberTab :member="props.member" /></TabsContent>
      <TabsContent value="reconciliation"><ReconciliationTab /></TabsContent>
      <TabsContent value="adjustments"><AdjustmentsTab /></TabsContent>
    </Tabs>
  </section>
</template>
