<script setup lang="ts">
import { useHead, useI18n } from '#imports';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import ApplicationsTab from './applications-tab.vue';
import PortfoliosTab from './portfolios-tab.vue';

/** Lead trader moderation (CPY-50): decide applications, suspend, hide and cap lead portfolios. */
const { t } = useI18n();
useHead({ title: () => t('admin.copyTrading.title') });
</script>

<template>
  <section class="w-full space-y-4">
    <h1 class="text-2xl font-extrabold">{{ $t('admin.copyTrading.title') }}</h1>
    <Tabs default-value="applications" class="w-full">
      <TabsList>
        <TabsTrigger value="applications">{{ $t('admin.copyTrading.tabs.applications') }}</TabsTrigger>
        <TabsTrigger value="portfolios">{{ $t('admin.copyTrading.tabs.portfolios') }}</TabsTrigger>
      </TabsList>
      <TabsContent value="applications"><ApplicationsTab /></TabsContent>
      <TabsContent value="portfolios"><PortfoliosTab /></TabsContent>
    </Tabs>
  </section>
</template>
