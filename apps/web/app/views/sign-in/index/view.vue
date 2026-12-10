<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import {
  type CodeChallenge,
  useSocialProviders,
  AuthCard,
  AuthCodeStep,
  AuthEmailStep,
  AuthLegalNote,
  AuthPasswordStep,
  AuthProviderButtons,
  useAuthMethods,
} from '~/features/auth';
import { computed, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { Check } from 'lucide-vue-next';
import { Button } from '~/shared/ui/button';
import { Separator } from '~/shared/ui/separator';

const { t } = useI18n();
useHead({ title: () => t('auth.signInTitle') });

/** Code flow: email first, then the code sent to it (WEB-24), only while codes are on (ACC-197). */
const challenge = ref<CodeChallenge | null>(null);
const lastEmail = ref('');
/** The "or" divider only separates two things: the Google button and the email form. */
const providers = useSocialProviders();
/** WEB-75: password first; the emailed code as the other way in when the server has it on. */
const methods = useAuthMethods();
const codeChosen = ref(false);
const showCode = computed(() => methods.emailCode.value && (codeChosen.value || !methods.password.value));
const showPassword = computed(() => methods.password.value && !showCode.value);

/** The products one sign-in opens, listed beside the card from `lg` up. */
const POINTS = ['spot', 'futures', 'binary', 'copy'] as const;

function onSent(next: CodeChallenge) {
  if ('email' in next) lastEmail.value = next.email;
  challenge.value = next;
}
</script>

<template>
  <div class="grid w-full max-w-5xl items-center gap-16 lg:grid-cols-[minmax(0,1fr)_26.25rem]">
    <aside class="hidden flex-col gap-5 lg:flex">
      <h2 class="text-4xl leading-tight font-bold text-balance">{{ $t('auth.aside.title') }}</h2>
      <p class="max-w-md text-15 text-muted-foreground">
        {{ methods.password.value ? $t('auth.aside.bodyPassword') : $t('auth.aside.body') }}
      </p>
      <ul class="flex flex-col gap-3">
        <li v-for="point in POINTS" :key="point" class="flex items-center gap-3 text-15">
          <span class="flex size-6 items-center justify-center rounded-sm bg-primary/15 text-link">
            <Check class="size-4" aria-hidden="true" />
          </span>
          {{ $t(`auth.aside.points.${point}`) }}
        </li>
      </ul>
    </aside>
    <AuthCard
      class="justify-self-center"
      :title="challenge ? $t('auth.code.title') : $t('auth.signInTitle')"
      :subtitle="challenge ? undefined : $t('auth.subtitle')"
    >
      <AuthCodeStep v-if="challenge" :challenge="challenge" @back="challenge = null" @resent="onSent" />
      <div v-else class="flex flex-col">
        <AuthProviderButtons />
        <div v-if="providers.any" class="my-5 flex items-center gap-3 text-xs text-muted-foreground">
          <Separator class="flex-1" />
          <span>{{ $t('auth.or') }}</span>
          <Separator class="flex-1" />
        </div>
        <AuthPasswordStep v-if="showPassword" :initial-email="lastEmail" />
        <AuthEmailStep v-else-if="showCode" :initial-email="lastEmail" @sent="onSent" />
        <div
          v-if="methods.password.value && methods.emailCode.value"
          class="mt-4 flex justify-center text-sm"
        >
          <Button
            type="button"
            variant="link"
            class="h-auto px-0 font-semibold"
            @click="codeChosen = !codeChosen"
          >
            {{ codeChosen ? $t('auth.password.usePassword') : $t('auth.password.useCode') }}
          </Button>
        </div>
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
  </div>
</template>
