<script setup lang="ts">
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
 * Google (Google's own rendered button). Hidden
 * when its client id is not configured, so a local setup without OAuth
 * credentials still offers the email code.
 */
const providers = useSocialProviders();
const { googleClientId, any: anyProvider } = providers;

const { locale } = useI18n();
const { run, pending, failure } = useMemberSignIn();
const message = useAuthFailureMessage(failure);
const authError = useErrorMessage('auth');
const googleContainer = ref<HTMLElement | null>(null);
/** Google's SDK did not load: shown in its own place. */
const googleFailure = ref<ApiFailure | null>(null);

async function mountGoogle() {
  if (!googleClientId || !googleContainer.value) return;
  googleFailure.value = await providers.mountGoogle(
    googleContainer.value,
    (idToken) => void run('google', { idToken }),
  );
}

onMounted(mountGoogle);
watch(locale, mountGoogle);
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
    <SharedFormError center :message="message" />
  </div>
</template>
