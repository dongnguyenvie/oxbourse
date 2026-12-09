<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import {
  type CodeChallenge,
  useSocialProviders,
  AuthCard,
  AuthCodeStep,
  AuthEmailStep,
  AuthLegalNote,
  AuthProviderButtons,
} from '~/features/auth';
import { ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { Separator } from '~/shared/ui/separator';

const { t } = useI18n();
useHead({ title: () => t('auth.signInTitle') });

/** Email first, then the code sent to it (ACC-122). */
const challenge = ref<CodeChallenge | null>(null);
const lastEmail = ref('');
/** The "or" divider only separates two things: the Google button and the email form. */
const providers = useSocialProviders();

function onSent(next: CodeChallenge) {
  if ('email' in next) lastEmail.value = next.email;
  challenge.value = next;
}
</script>

<template>
  <AuthCard
    :title="challenge ? $t('auth.code.title') : $t('auth.signInTitle')"
    :subtitle="challenge ? undefined : $t('auth.subtitle')"
    :mark="challenge ? 'plum' : 'brand'"
  >
    <AuthCodeStep v-if="challenge" :challenge="challenge" @back="challenge = null" @resent="onSent" />
    <div v-else class="flex flex-col">
      <AuthProviderButtons />
      <div
        v-if="providers.any"
        class="my-5.5 flex items-center gap-3.5 text-xs font-bold tracking-[0.08em] text-muted-foreground uppercase"
      >
        <Separator class="flex-1" />
        <span>{{ $t('auth.or') }}</span>
        <Separator class="flex-1" />
      </div>
      <AuthEmailStep :initial-email="lastEmail" @sent="onSent" />
    </div>
    <template #footer>
      <AuthLegalNote />
      <!-- ACC-46: no other identity, no self-service recovery. -->
      <NuxtLink
        :to="ROUTES.public.support"
        class="text-xs text-muted-foreground underline underline-offset-2 hover:text-foreground"
      >
        {{ $t('auth.troubleSigningIn') }}
      </NuxtLink>
    </template>
  </AuthCard>
</template>
