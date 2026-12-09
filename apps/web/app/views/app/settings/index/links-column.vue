<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';

/** Settings, left column: links to the safety center and the data export. */
</script>

<template>
  <div class="flex flex-col gap-6">
    <Card>
      <CardHeader>
        <CardTitle>{{ $t('safety.center.title') }}</CardTitle>
        <CardDescription>{{ $t('safety.center.settingsHint') }}</CardDescription>
      </CardHeader>
      <CardContent>
        <Button variant="outline" class="rounded-full" as-child>
          <NuxtLink :to="ROUTES.app.safety">{{ $t('safety.center.open') }}</NuxtLink>
        </Button>
      </CardContent>
    </Card>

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
