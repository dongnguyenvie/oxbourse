<script setup lang="ts">
import type { NuxtError } from '#app';
import { FileQuestion, TriangleAlert } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { computed } from 'vue';
import { clearError, useHead, useI18n, useLocalePath } from '#imports';
import { NuxtLayout } from '#components';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import { useTitleTemplate } from '~/shared/composables/use-title-template';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';

/**
 * WEB-12g: every unknown URL and every unhandled error lands here, inside the
 * public layout, with a way back home. Not indexed.
 */
const props = defineProps<{ error: NuxtError }>();

const { t } = useI18n();
const localePath = useLocalePath();

const notFound = computed(() => props.error.statusCode === 404);

// The error page replaces app.vue, so it brings the title template along.
useTitleTemplate(() => t('brand.name'));
useHead({
  title: () => t(notFound.value ? 'errorPage.notFoundTitle' : 'errorPage.genericTitle'),
  meta: [{ name: 'robots', content: 'noindex' }],
});

function goHome() {
  void clearError({ redirect: localePath({ path: ROUTES.public.home }) });
}
</script>

<template>
  <NuxtLayout name="default">
    <section class="mx-auto w-full max-w-xl px-4 py-16 sm:px-6">
      <Card class="rounded-2xl">
        <SharedEmptyState
          :icon="notFound ? FileQuestion : TriangleAlert"
          :title="$t(notFound ? 'errorPage.notFoundTitle' : 'errorPage.genericTitle')"
          :description="$t(notFound ? 'errorPage.notFoundBody' : 'errorPage.genericBody')"
        >
          <p class="mb-4 text-xs text-muted-foreground">
            {{ $t('errorPage.code', { code: error.statusCode }) }}
          </p>
          <Button variant="primary" size="lg" @click="goHome">{{ $t('errorPage.home') }}</Button>
        </SharedEmptyState>
      </Card>
    </section>
  </NuxtLayout>
</template>
