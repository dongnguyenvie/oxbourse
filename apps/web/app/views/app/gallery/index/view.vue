<script setup lang="ts">
import { Search, Users } from 'lucide-vue-next';
import { PhotosPhotoGrid, useMemberDirectory, useMyPhotos } from '~/features/photos';
import { SafetyActionsMenu, useSafety } from '~/features/safety';
import { ReportContext } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import { watchDebounced } from '@vueuse/core';
import { computed, onMounted, useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import SharedLoadError from '~/shared/components/load-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Avatar, AvatarFallback, AvatarImage } from '~/shared/ui/avatar';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Skeleton } from '~/shared/ui/skeleton';

/**
 * Gallery: the member's own photos (upload, list, delete, reorder) and the
 * members list, where each row opens that member's gallery and offers block
 * and report.
 */
const { t } = useI18n();
useHead({ title: () => t('gallery.title') });

const mine = useMyPhotos();
const directory = useMemberDirectory();
const safety = useSafety();

const visible = computed(() =>
  directory.items.value.filter((card) => !safety.blocked.value.includes(card.id)),
);

onMounted(() => {
  void mine.refresh();
  void directory.refresh();
});
watchDebounced(directory.query, () => void directory.refresh(), { debounce: 300 });
</script>

<template>
  <section class="flex flex-col gap-6 px-4 py-6 sm:px-6 md:py-8">
    <h1 class="text-2xl font-extrabold">{{ $t('gallery.title') }}</h1>

    <Card>
      <CardHeader>
        <CardTitle>{{ $t('gallery.mine.title') }}</CardTitle>
        <CardDescription>{{ $t('gallery.mine.body') }}</CardDescription>
      </CardHeader>
      <CardContent>
        <PhotosPhotoGrid :state="mine" />
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2">
          <Users class="size-5" />{{ $t('gallery.members.title') }}
        </CardTitle>
        <CardDescription>{{ $t('gallery.members.body') }}</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-col gap-4">
        <div class="relative">
          <Search class="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            v-model="directory.query.value"
            type="search"
            class="pl-9"
            :placeholder="$t('gallery.members.search')"
            :aria-label="$t('gallery.members.search')"
          />
        </div>

        <div v-if="directory.loading.value && !directory.items.value.length" class="flex flex-col gap-3">
          <Skeleton v-for="n in 3" :key="n" class="h-14 w-full rounded-xl" />
        </div>
        <SharedLoadError v-else-if="directory.failure.value" @retry="directory.refresh" />
        <SharedEmptyState v-else-if="!visible.length" :title="$t('gallery.members.empty')" :icon="Users" />
        <ul v-else class="flex flex-col divide-y divide-border">
          <li v-for="card in visible" :key="card.id" class="flex items-center gap-3 py-3">
            <NuxtLink
              :to="ROUTES.app.galleryMember(card.id)"
              class="flex min-w-0 flex-1 items-center gap-3 rounded-xl focus-visible:outline-2 focus-visible:outline-ring"
            >
              <Avatar class="size-12 shrink-0">
                <AvatarImage v-if="card.photoUrl" :src="card.photoUrl" :alt="card.name" />
                <AvatarFallback>{{ card.name[0] }}</AvatarFallback>
              </Avatar>
              <span class="min-w-0 flex-1 truncate font-semibold">{{ card.name }}</span>
            </NuxtLink>
            <SafetyActionsMenu
              :target="{ userId: card.id, name: card.name, context: ReportContext.PROFILE }"
            />
          </li>
        </ul>

        <Button
          v-if="directory.hasNextPage.value"
          variant="outline"
          class="self-center rounded-full"
          :disabled="directory.loading.value"
          @click="directory.loadMore"
        >
          <SharedSpinner v-if="directory.loading.value" size="sm" />
          {{ $t('gallery.members.more') }}
        </Button>
      </CardContent>
    </Card>
  </section>
</template>
