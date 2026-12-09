<script setup lang="ts">
import { FileText } from 'lucide-vue-next';
import { Locale, type LegalDocumentType } from '@repo/core';
import { usePublicSeo } from '~/features/marketing';
import { fetchLegalDocument } from '../legal-api';
import { renderMarkdown } from '../render-markdown';
import { computed } from 'vue';
import { setResponseStatus, useAsyncData, useI18n, useRequestEvent } from '#imports';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';

const props = defineProps<{
  type: LegalDocumentType;
  /** Key under `legal.*` (title) and `legal.descriptions.*`. */
  pageKey: 'terms' | 'privacy' | 'communityGuidelines';
}>();

const { t, locale } = useI18n();
const fmt = useFormat();

const requestedLocale = computed(() => (locale.value === 'vi' ? Locale.VI : Locale.EN));

// Rendered on the server so crawlers and the store reviewers get the text
// without running JS (WEB-10); the key carries the locale so /vi/ never reuses
// the English payload.
// Wrapped so "not published" is a value: useAsyncData must not resolve to null.
const {
  data: result,
  error,
  refresh,
  status,
} = await useAsyncData(
  () => `legal-${props.type}-${requestedLocale.value}`,
  async () => ({ doc: await fetchLegalDocument(props.type, requestedLocale.value) }),
  { watch: [requestedLocale] },
);
const data = computed(() => result.value?.doc ?? null);

// WEB-12c: an API failure answers 503 so a crawler does not index it as the
// document; an unpublished document is a normal 200 page kept out of the index.
if (import.meta.server && error.value) setResponseStatus(useRequestEvent()!, 503);

const html = computed(() => (data.value ? renderMarkdown(data.value.content) : ''));
const showsFallback = computed(() => !!data.value && data.value.locale !== requestedLocale.value);

const publishedOn = computed(() => fmt.calendarDate(data.value?.publishedAt));

usePublicSeo(() => ({
  title: t(`legal.${props.pageKey}.title`),
  description: t(`legal.descriptions.${props.pageKey}`),
  noindex: !data.value,
}));
</script>

<template>
  <article class="mx-auto w-full max-w-3xl px-4 py-10 sm:px-6 sm:py-14">
    <header class="border-b border-border pb-6">
      <h1 class="font-display text-3xl font-bold text-foreground sm:text-4xl">
        {{ $t(`legal.${pageKey}.title`) }}
      </h1>
      <p v-if="data" class="mt-3 text-sm text-muted-foreground">
        {{ $t('legal.version', { version: data.version }) }} ·
        {{ $t('legal.published', { date: publishedOn }) }}
      </p>
      <p v-if="showsFallback" class="mt-2 text-sm text-muted-foreground">{{ $t('legal.englishOnly') }}</p>
    </header>

    <!-- eslint-disable-next-line vue/no-v-html -- renderMarkdown escapes the source; only whitelisted tags come out -->
    <div
      v-if="data"
      class="mt-8 text-base leading-7 text-foreground [&_a]:font-semibold [&_a]:text-primary [&_a]:underline [&_blockquote]:border-l-4 [&_blockquote]:border-border [&_blockquote]:pl-4 [&_blockquote]:text-muted-foreground [&_code]:rounded [&_code]:bg-muted [&_code]:px-1 [&_h1]:mt-10 [&_h1]:text-2xl [&_h1]:font-bold [&_h2]:mt-10 [&_h2]:text-xl [&_h2]:font-bold [&_h3]:mt-8 [&_h3]:text-lg [&_h3]:font-semibold [&_h4]:mt-6 [&_h4]:font-semibold [&_hr]:my-8 [&_hr]:border-border [&_li]:mt-1.5 [&_ol]:mt-4 [&_ol]:list-decimal [&_ol]:pl-6 [&_p]:mt-4 [&_ul]:mt-4 [&_ul]:list-disc [&_ul]:pl-6"
      v-html="html"
    />

    <Card v-else-if="status !== 'pending'" class="mt-8 py-0">
      <SharedEmptyState
        :icon="FileText"
        :title="$t(error ? 'legal.loadFailedTitle' : 'legal.missingTitle')"
        :description="$t(error ? 'legal.loadFailedBody' : 'legal.missingBody')"
      >
        <Button v-if="error" variant="outline" @click="refresh()">{{ $t('common.retry') }}</Button>
      </SharedEmptyState>
    </Card>
  </article>
</template>
