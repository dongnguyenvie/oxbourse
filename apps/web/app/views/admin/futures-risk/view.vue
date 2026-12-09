<script setup lang="ts">
import { useHead, useI18n } from '#imports';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import FundingTab from './funding-tab.vue';
import InsuranceTab from './insurance-tab.vue';
import LiquidationsTab from './liquidations-tab.vue';
import ParamsTab from './params-tab.vue';
import PositionsTab from './positions-tab.vue';

/** Futures risk (XAD-32): positions near liquidation, liquidations, funding history, insurance fund, per-symbol risk parameters. */
const { t } = useI18n();
useHead({ title: () => t('admin.futuresRisk.title') });
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.futuresRisk.title') }}</h1>
    <Tabs default-value="positions" class="w-full">
      <TabsList>
        <TabsTrigger value="positions">{{ $t('admin.futuresRisk.tabs.positions') }}</TabsTrigger>
        <TabsTrigger value="liquidations">{{ $t('admin.futuresRisk.tabs.liquidations') }}</TabsTrigger>
        <TabsTrigger value="funding">{{ $t('admin.futuresRisk.tabs.funding') }}</TabsTrigger>
        <TabsTrigger value="insurance">{{ $t('admin.futuresRisk.tabs.insurance') }}</TabsTrigger>
        <TabsTrigger value="params">{{ $t('admin.futuresRisk.tabs.params') }}</TabsTrigger>
      </TabsList>
      <TabsContent value="positions"><PositionsTab /></TabsContent>
      <TabsContent value="liquidations"><LiquidationsTab /></TabsContent>
      <TabsContent value="funding"><FundingTab /></TabsContent>
      <TabsContent value="insurance"><InsuranceTab /></TabsContent>
      <TabsContent value="params"><ParamsTab /></TabsContent>
    </Tabs>
  </section>
</template>
