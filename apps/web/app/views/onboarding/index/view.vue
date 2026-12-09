<script setup lang="ts">
import { useSession } from '~/core/session/composables/use-session';
import { ErrorCode } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import { OnboardingStep } from '@repo/core';
import { AnalyticsEvent, track } from '~/core/analytics/analytics';
import { safeRedirect } from '~/features/auth';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useOnboarding, ONBOARDING_STEPS } from '~/features/onboarding';
import StepForm from './step-form.vue';
import { computed, onMounted, ref, watch } from 'vue';
import { navigateTo, useHead, useI18n, useRoute } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '~/shared/ui/card';
import { Skeleton } from '~/shared/ui/skeleton';

const { t } = useI18n();
const route = useRoute();
const { signOut } = useSession();
const state = useOnboarding();
const errorMessage = useErrorMessage('onboarding');
const message = computed(() => errorMessage(state.failure.value));

const STEP_KEYS = { [OnboardingStep.NAME]: 'name' } as const;

const stepKey = computed(() => STEP_KEYS[state.step.value]);
const loaded = ref(false);
const progress = computed(() => Math.round(((state.index.value + 1) / ONBOARDING_STEPS.length) * 100));

useHead({ title: () => t('onboarding.title') });

onMounted(async () => {
  await state.start();
  loaded.value = true;
});

// One view per step shown.
watch(
  () => (loaded.value ? stepKey.value : null),
  (step) => {
    if (step) track(AnalyticsEvent.ONBOARDING_STEP_VIEWED, { step });
  },
  { immediate: true },
);

watch(state.done, (value) => {
  if (value) void navigateTo(safeRedirect(route.query.redirect) ?? ROUTES.app.home, { replace: true });
});

watch(
  () => state.failure.value,
  (failure) => {
    // completeOnboarding refuses until the current Terms / Privacy are accepted (ACC-27).
    if (failure?.code === ErrorCode.ONBOARDING_INCOMPLETE && failure.extras.consentRequired) {
      void navigateTo({ path: ROUTES.auth.consent, query: route.query }, { replace: true });
    }
  },
);

async function leave() {
  await signOut();
  await navigateTo(ROUTES.auth.signIn, { replace: true });
}
</script>

<template>
  <Card class="w-full max-w-sm">
    <template v-if="!loaded || state.done.value">
      <CardContent class="flex flex-col gap-4 py-4">
        <Skeleton class="h-6 w-2/3" />
        <Skeleton class="h-(--control-h-lg) w-full" />
        <Skeleton class="h-(--control-h-lg) w-full" />
      </CardContent>
    </template>

    <template v-else-if="!state.me.value">
      <CardHeader class="text-center">
        <CardTitle>{{ $t('onboarding.loadFailed') }}</CardTitle>
        <CardDescription v-if="message">{{ message }}</CardDescription>
      </CardHeader>
      <CardFooter>
        <Button variant="primary" size="lg" class="w-full" @click="state.start()">{{
          $t('onboarding.retry')
        }}</Button>
      </CardFooter>
    </template>

    <template v-else>
      <CardHeader class="gap-3">
        <div class="flex items-center gap-2">
          <div
            class="h-1.5 flex-1 overflow-hidden rounded-full bg-muted"
            role="progressbar"
            :aria-valuenow="state.index.value + 1"
            aria-valuemin="1"
            :aria-valuemax="ONBOARDING_STEPS.length"
            :aria-label="
              $t('onboarding.progress', { step: state.index.value + 1, total: ONBOARDING_STEPS.length })
            "
          >
            <div class="bg-brand h-full rounded-full transition-all" :style="{ width: `${progress}%` }" />
          </div>
        </div>
        <CardTitle class="font-display text-26 leading-tight font-bold">{{
          $t(`onboarding.${stepKey}.title`)
        }}</CardTitle>
        <CardDescription>{{ $t(`onboarding.${stepKey}.subtitle`) }}</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-col gap-4">
        <StepForm :state="state" :step-key="stepKey" />
        <SharedFormError :message="message" />
      </CardContent>
      <CardFooter class="justify-center">
        <Button variant="link" size="sm" class="text-muted-foreground" @click="leave">{{
          $t('auth.signOut')
        }}</Button>
      </CardFooter>
    </template>
  </Card>
</template>
