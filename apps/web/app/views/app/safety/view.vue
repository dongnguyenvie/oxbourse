<script setup lang="ts">
import { ArrowLeft, BookOpen, Images, LifeBuoy, ShieldCheck } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';

/**
 * Safety center: where block and report start (from the members list and a
 * member's gallery), the Community Guidelines and support.
 */
const { t } = useI18n();
useHead({ title: () => t('safety.center.title') });
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 sm:px-6 md:py-8">
    <header class="flex items-center gap-3">
      <Button variant="ghost" size="icon" as-child>
        <NuxtLink :to="ROUTES.app.settings" :aria-label="$t('settings.title')">
          <ArrowLeft class="size-5" />
        </NuxtLink>
      </Button>
      <h1 class="text-2xl font-extrabold">{{ $t('safety.center.title') }}</h1>
    </header>

    <Card>
      <CardHeader>
        <CardTitle>{{ $t('safety.center.membersTitle') }}</CardTitle>
        <CardDescription>{{ $t('safety.center.membersBody') }}</CardDescription>
      </CardHeader>
      <CardContent>
        <Button variant="outline" class="rounded-full" as-child>
          <NuxtLink :to="ROUTES.app.gallery">
            <Images class="size-4" />
            {{ $t('safety.center.membersLink') }}
          </NuxtLink>
        </Button>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2"
          ><ShieldCheck class="size-5" />{{ $t('safety.center.helpTitle') }}</CardTitle
        >
        <CardDescription>{{ $t('safety.center.helpBody') }}</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-col gap-2 sm:flex-row">
        <Button variant="outline" class="rounded-full" as-child>
          <NuxtLink :to="ROUTES.public.communityGuidelines" target="_blank">
            <BookOpen class="size-4" />
            {{ $t('safety.center.guidelines') }}
          </NuxtLink>
        </Button>
        <Button variant="outline" class="rounded-full" as-child>
          <NuxtLink :to="ROUTES.public.support" target="_blank">
            <LifeBuoy class="size-4" />
            {{ $t('safety.center.support') }}
          </NuxtLink>
        </Button>
      </CardContent>
    </Card>
  </section>
</template>
