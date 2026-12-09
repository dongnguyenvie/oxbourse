<script setup lang="ts">
import { usePublicSeo } from '~/features/marketing';
import { useI18n } from '#imports';
import { SupportRequestForm } from '~/features/support';
import { Card, CardContent } from '~/shared/ui/card';

const { t } = useI18n();
usePublicSeo(() => ({ title: t('support.title'), description: t('support.description') }));

const faq = ['account', 'safety', 'delete', 'report'] as const;
</script>

<template>
  <div class="mx-auto w-full max-w-3xl px-4 py-10 sm:px-6 sm:py-14 lg:max-w-6xl">
    <h1 class="font-display text-3xl font-bold text-foreground sm:text-4xl">{{ $t('support.title') }}</h1>
    <p class="mt-3 max-w-2xl text-muted-foreground">{{ $t('support.intro') }}</p>

    <!-- QA-20: form and FAQ side by side on desktop so the page does not leave its right half empty -->
    <div class="mt-8 grid gap-12 lg:grid-cols-[minmax(0,1fr)_minmax(0,24rem)] lg:items-start lg:gap-10">
      <Card>
        <CardContent>
          <SupportRequestForm />
        </CardContent>
      </Card>

      <section :aria-labelledby="'faq-title'" class="lg:sticky lg:top-24">
        <h2 id="faq-title" class="font-display text-2xl font-bold text-foreground">
          {{ $t('support.faq.title') }}
        </h2>
        <p class="mt-1 text-sm text-muted-foreground">{{ $t('support.faq.placeholder') }}</p>
        <div class="mt-4 divide-y divide-border rounded-xl border border-border bg-card">
          <details v-for="key in faq" :key="key" class="group px-5 py-4">
            <summary class="cursor-pointer list-none font-semibold text-foreground marker:hidden">
              {{ $t(`support.faq.items.${key}.q`) }}
            </summary>
            <p class="mt-2 text-sm leading-6 text-muted-foreground">{{ $t(`support.faq.items.${key}.a`) }}</p>
          </details>
        </div>
      </section>
    </div>
  </div>
</template>
