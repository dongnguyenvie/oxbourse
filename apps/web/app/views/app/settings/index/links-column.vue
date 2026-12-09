<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';

/** Settings, left column: the data export link. */
</script>

<template>
  <div class="flex flex-col gap-6">
    <Card>
      <CardHeader>
        <CardTitle>{{ $t('settings.dataExport.title') }}</CardTitle>
        <CardDescription>{{ $t('settings.dataExport.hint') }}</CardDescription>
      </CardHeader>
      <CardContent>
        <Button variant="outline" class="rounded-full" as-child>
          <NuxtLink :to="ROUTES.app.settingsData">{{ $t('settings.dataExport.open') }}</NuxtLink>
        </Button>
      </CardContent>
    </Card>
  </div>
</template>
