<script setup lang="ts">
import { ArrowLeft } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { SettingsDataExportCard } from '~/features/settings';
import { Button } from '~/shared/ui/button';
import { Card, CardContent } from '~/shared/ui/card';

/** Settings → Download my data (ACC-145); the "your data is ready" email links here (ACC-142). */
const { t } = useI18n();
useHead({ title: () => t('settings.dataExport.title') });
</script>

<template>
  <div class="mx-auto flex w-full max-w-xl flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex items-center gap-3">
      <Button variant="ghost" size="icon" as-child>
        <NuxtLink :to="ROUTES.app.settings" :aria-label="$t('settings.title')">
          <ArrowLeft class="size-5" />
        </NuxtLink>
      </Button>
      <h1 class="text-2xl font-extrabold">{{ $t('settings.dataExport.title') }}</h1>
    </header>
    <Card>
      <CardContent>
        <SettingsDataExportCard />
      </CardContent>
    </Card>
  </div>
</template>
