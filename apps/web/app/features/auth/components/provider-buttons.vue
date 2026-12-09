<script setup lang="ts">
import { FacebookTokenKind } from '@repo/core';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useAuthFailureMessage } from '../composables/use-auth-failure-message';
import { useMemberSignIn } from '../composables/use-member-sign-in';
import { useSocialProviders } from '../composables/use-social-providers';
import { onMounted, ref, watch } from 'vue';
import { useI18n } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';

/**
 * Google (Google's own rendered button), Apple (popup) and Facebook (JS SDK popup). Either is hidden
 * when its client id is not configured, so a local setup without OAuth
 * credentials still offers the email code.
 */
const providers = useSocialProviders();
const { googleClientId, facebookAppId, appleServicesId, facebookReady, any: anyProvider } = providers;

const { locale } = useI18n();
const { run, pending, failure } = useMemberSignIn();
const message = useAuthFailureMessage(failure);
const authError = useErrorMessage('auth');
const googleContainer = ref<HTMLElement | null>(null);
/** A provider whose SDK did not load: shown in its own place, the others stay usable. */
const googleFailure = ref<ApiFailure | null>(null);
const facebookFailure = ref<ApiFailure | null>(null);

async function mountGoogle() {
  if (!googleClientId || !googleContainer.value) return;
  googleFailure.value = await providers.mountGoogle(
    googleContainer.value,
    (idToken) => void run('google', { idToken }),
  );
}

onMounted(async () => {
  void mountGoogle();
  facebookFailure.value = await providers.loadFacebook();
});
watch(locale, mountGoogle);

async function signInWithApple() {
  failure.value = null;
  const apple = await providers.appleToken();
  failure.value = apple.failure;
  if (apple.data) await run('apple', { ...apple.data });
}

async function signInWithFacebook() {
  failure.value = null;
  const facebook = await providers.facebookToken();
  failure.value = facebook.failure;
  if (facebook.data) await run('facebook', { token: facebook.data, kind: FacebookTokenKind.ACCESS_TOKEN });
}
</script>

<template>
  <div v-if="anyProvider" class="flex flex-col items-stretch gap-2.5">
    <div
      v-if="googleClientId"
      class="flex min-h-(--control-h-lg) justify-center"
      :class="{ 'pointer-events-none opacity-60': pending }"
    >
      <div ref="googleContainer" class="flex w-full justify-center" />
      <p v-if="googleFailure" class="text-sm text-muted-foreground">{{ authError(googleFailure) }}</p>
    </div>
    <Button
      v-if="appleServicesId"
      type="button"
      variant="store"
      size="lg"
      class="w-full rounded-full"
      :disabled="pending"
      @click="signInWithApple"
    >
      <svg viewBox="0 0 24 24" aria-hidden="true" class="size-5 fill-current">
        <path
          d="M16.37 12.62c-.02-2.35 1.92-3.48 2.01-3.54-1.1-1.6-2.8-1.82-3.4-1.85-1.44-.15-2.82.85-3.55.85-.74 0-1.86-.83-3.06-.81-1.57.02-3.03.92-3.84 2.33-1.64 2.84-.42 7.04 1.18 9.34.78 1.13 1.71 2.4 2.93 2.35 1.18-.05 1.62-.76 3.04-.76 1.42 0 1.82.76 3.06.74 1.27-.02 2.07-1.15 2.84-2.28.9-1.31 1.27-2.58 1.29-2.65-.03-.01-2.47-.95-2.5-3.72ZM14.04 5.73c.65-.79 1.09-1.88.97-2.97-.94.04-2.07.62-2.74 1.41-.6.7-1.13 1.81-.99 2.88 1.05.08 2.12-.53 2.76-1.32Z"
        />
      </svg>
      {{ $t('auth.apple') }}
    </Button>
    <Button
      v-if="facebookAppId"
      type="button"
      size="lg"
      class="w-full bg-facebook text-white hover:bg-facebook/90"
      :disabled="pending || !facebookReady"
      @click="signInWithFacebook"
    >
      <span class="flex size-5 items-center justify-center text-lg font-extrabold leading-none">f</span>
      {{ $t('auth.facebook') }}
    </Button>
    <p v-if="facebookFailure" class="text-center text-sm text-muted-foreground">
      {{ authError(facebookFailure) }}
    </p>
    <SharedFormError center :message="message" />
  </div>
</template>
