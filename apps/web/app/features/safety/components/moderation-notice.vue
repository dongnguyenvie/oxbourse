<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useModerationNotices } from '../composables/use-moderation-notices';
import { computed, ref } from 'vue';
import { useI18n, useLocalePath } from '#imports';
import { NuxtLink } from '#components';
import SharedFormError from '~/shared/components/form-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';

/**
 * Moderator warnings (MOD-36..38): checked after sign-in (the app layout mounts
 * this) and whenever the tab regains focus, shown one at a time as a dialog that
 * only "I understand" closes. The Community Guidelines open in a new tab.
 */
const { t } = useI18n();
const fmt = useFormat();
const localePath = useLocalePath();
const errorMessage = useErrorMessage('safety');

const { current, acknowledging, acknowledge: acknowledgeCurrent } = useModerationNotices();
const failure = ref<ApiFailure | null>(null);
const body = computed(() => {
  if (!current.value) return '';
  const date = fmt.date(current.value.createdAt);
  return t('safety.moderationNotice.body', { date });
});

async function acknowledge() {
  if (!current.value || acknowledging.value) return;
  // The old message goes while the request runs.
  failure.value = null;
  failure.value = await acknowledgeCurrent();
}
</script>

<template>
  <Dialog :open="!!current">
    <DialogContent
      class="max-w-md rounded-lg"
      :show-close-button="false"
      @escape-key-down.prevent
      @pointer-down-outside.prevent
      @interact-outside.prevent
    >
      <DialogHeader>
        <DialogTitle>{{ $t('safety.moderationNotice.title') }}</DialogTitle>
        <DialogDescription>{{ body }}</DialogDescription>
      </DialogHeader>
      <NuxtLink
        :to="localePath({ path: ROUTES.public.communityGuidelines })"
        target="_blank"
        rel="noopener"
        class="text-sm font-medium text-primary underline underline-offset-4"
      >
        {{ $t('safety.moderationNotice.guidelines') }}
      </NuxtLink>
      <SharedFormError :message="errorMessage(failure)" />
      <DialogFooter>
        <Button class="rounded-full" :disabled="acknowledging" @click="acknowledge">
          {{ $t('safety.moderationNotice.acknowledge') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
