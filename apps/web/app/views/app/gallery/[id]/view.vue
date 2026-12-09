<script setup lang="ts">
import { ArrowLeft, ImageOff } from 'lucide-vue-next';
import { useMemberPhotos } from '~/features/photos';
import { SafetyActionsMenu } from '~/features/safety';
import { ErrorCode, ReportContext } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { ROUTES } from '~/core/navigation/routes';
import { onMounted, useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';
import { Skeleton } from '~/shared/ui/skeleton';

/**
 * Another member's gallery (read-only) with the block and report menu. The
 * API answers `NOT_FOUND` when the member is hidden or blocked.
 */
const props = defineProps<{ id: string }>();

const { t } = useI18n();
useHead({ title: () => t('gallery.member.title') });

const { photos, loading, failure, refresh } = useMemberPhotos(() => props.id);
const photoError = useErrorMessage('photos');

onMounted(refresh);
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 sm:px-6 md:py-8">
    <header class="flex items-center gap-3">
      <Button variant="ghost" size="icon" as-child>
        <NuxtLink :to="ROUTES.app.gallery" :aria-label="$t('gallery.title')">
          <ArrowLeft class="size-5" />
        </NuxtLink>
      </Button>
      <h1 class="flex-1 text-2xl font-extrabold">{{ $t('gallery.member.title') }}</h1>
      <SafetyActionsMenu
        :target="{ userId: id, name: null, context: ReportContext.PROFILE, leaveTo: ROUTES.app.gallery }"
      />
    </header>

    <div v-if="loading && !photos.length" class="grid grid-cols-3 gap-2">
      <Skeleton v-for="n in 6" :key="n" class="aspect-[3/4] rounded-xl" />
    </div>
    <SharedEmptyState
      v-else-if="failure?.code === ErrorCode.NOT_FOUND"
      :title="photoError(failure) ?? ''"
      :icon="ImageOff"
    />
    <SharedLoadError v-else-if="failure" @retry="refresh" />
    <SharedEmptyState v-else-if="!photos.length" :title="$t('gallery.member.empty')" :icon="ImageOff" />
    <ul v-else class="grid grid-cols-3 gap-2">
      <li v-for="photo in photos" :key="photo.id" class="aspect-[3/4] overflow-hidden rounded-xl bg-muted">
        <img :src="photo.url" alt="" class="size-full object-cover" />
      </li>
    </ul>
  </section>
</template>
