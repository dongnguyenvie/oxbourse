<script setup lang="ts">
import { useSession } from '~/core/session/composables/use-session';
import { ROUTES } from '~/core/navigation/routes';
import {
  nextMemberRoute,
  safeRedirect,
  useAuthFailureMessage,
  useAcceptConsent,
  AuthCard,
} from '~/features/auth';
import type { ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';
import { ref } from 'vue';
import { navigateTo, useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Checkbox } from '~/shared/ui/checkbox';

const props = defineProps<{ redirect?: unknown }>();

const { t } = useI18n();
useHead({ title: () => t('auth.consent.title') });

const store = useSessionStore();
const { signOut } = useSession();
const consent = useAcceptConsent();

const terms = ref(false);
const privacy = ref(false);
const failure = ref<ApiFailure | null>(null);
const message = useAuthFailureMessage(failure);

async function accept() {
  failure.value = await consent.accept();
  if (failure.value) return;
  store.$patch({ needsConsent: false });
  await navigateTo(
    nextMemberRoute(
      { memberStatus: store.memberStatus ?? '', needsConsent: false },
      safeRedirect(props.redirect),
    ),
    { replace: true },
  );
}

async function leave() {
  await signOut();
  await navigateTo(ROUTES.auth.signIn, { replace: true });
}
</script>

<template>
  <AuthCard :title="$t('auth.consent.title')" :subtitle="$t('auth.consent.subtitle')" mark="plum">
    <div class="flex flex-col gap-3">
      <label class="flex items-start gap-3 rounded-lg border border-border bg-secondary px-4 py-3.5 text-sm">
        <Checkbox v-model="terms" class="mt-0.5" />
        <i18n-t keypath="auth.consent.acceptTerms" tag="span">
          <template #link>
            <NuxtLink
              :to="ROUTES.public.terms"
              target="_blank"
              class="font-bold text-primary underline underline-offset-2"
            >
              {{ $t('nav.public.terms') }}
            </NuxtLink>
          </template>
        </i18n-t>
      </label>
      <label class="flex items-start gap-3 rounded-lg border border-border bg-secondary px-4 py-3.5 text-sm">
        <Checkbox v-model="privacy" class="mt-0.5" />
        <i18n-t keypath="auth.consent.acceptPrivacy" tag="span">
          <template #link>
            <NuxtLink
              :to="ROUTES.public.privacy"
              target="_blank"
              class="font-bold text-primary underline underline-offset-2"
            >
              {{ $t('nav.public.privacy') }}
            </NuxtLink>
          </template>
        </i18n-t>
      </label>
      <SharedFormError :message="message" />
      <Button
        variant="primary"
        size="lg"
        class="mt-2 w-full"
        :disabled="!terms || !privacy || consent.pending.value"
        @click="accept"
      >
        {{ $t('auth.consent.accept') }}
      </Button>
      <Button variant="ghost" class="w-full" @click="leave">{{ $t('auth.signOut') }}</Button>
    </div>
  </AuthCard>
</template>
