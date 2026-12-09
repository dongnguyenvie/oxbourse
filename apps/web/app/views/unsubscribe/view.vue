<script setup lang="ts">
import { CheckCircle2 } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { ErrorCode } from '@repo/core';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { unsubscribeMarketingEmail, usePublicSeo } from '~/features/marketing';
import { ref } from 'vue';
import { useHead, useI18n, useLocalePath } from '#imports';
import { NuxtLink } from '#components';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Button } from '~/shared/ui/button';
import { Card, CardContent } from '~/shared/ui/card';

const props = defineProps<{ token: string }>();

const { t } = useI18n();
const localePath = useLocalePath();
usePublicSeo(() => ({
  title: t('marketing.unsubscribe.title'),
  description: t('marketing.unsubscribe.intro'),
}));
useHead({ meta: [{ name: 'robots', content: 'noindex' }] });

const state = ref<'idle' | 'busy' | 'done' | 'invalid'>(props.token ? 'idle' : 'invalid');
const failure = ref<ApiFailure | null>(null);
const errorMessage = useErrorMessage('marketing.unsubscribe');

async function confirm() {
  state.value = 'busy';
  failure.value = null;
  failure.value = await unsubscribeMarketingEmail(props.token);
  if (!failure.value) state.value = 'done';
  else state.value = failure.value.code === ErrorCode.INVALID_UNSUBSCRIBE_TOKEN ? 'invalid' : 'idle';
}
</script>

<template>
  <div class="mx-auto w-full max-w-xl px-4 py-10 sm:px-6 sm:py-14">
    <h1 class="font-display text-3xl font-bold text-foreground">{{ $t('marketing.unsubscribe.title') }}</h1>
    <Card class="mt-8">
      <CardContent class="space-y-4">
        <template v-if="state === 'done'">
          <div class="flex items-start gap-3">
            <CheckCircle2 class="mt-0.5 size-5 shrink-0 text-primary" />
            <p>{{ $t('marketing.unsubscribe.done') }}</p>
          </div>
          <p class="text-sm text-muted-foreground">{{ $t('marketing.unsubscribe.doneHint') }}</p>
        </template>
        <p v-else-if="state === 'invalid'" class="text-destructive">
          {{ $t('marketing.unsubscribe.invalid') }}
        </p>
        <template v-else>
          <p>{{ $t('marketing.unsubscribe.intro') }}</p>
          <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
          <Button variant="primary" :disabled="state === 'busy'" @click="confirm">
            <SharedSpinner v-if="state === 'busy'" />
            {{ $t('marketing.unsubscribe.confirm') }}
          </Button>
        </template>
        <NuxtLink
          :to="localePath({ path: ROUTES.public.home })"
          class="block text-sm text-muted-foreground hover:underline"
          >{{ $t('marketing.unsubscribe.home') }}</NuxtLink
        >
      </CardContent>
    </Card>
  </div>
</template>
