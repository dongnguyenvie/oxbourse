<script setup lang="ts">
import { ErrorCode } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import {
  useAdminErrorMessage,
  adminSignIn,
  adminTotpSetup,
  adminVerifyTotp,
  type AdminTotpSetup,
  AdminSignInCodeForm,
  AdminSignInCredentialsStep,
  AdminSignInEnrolStep,
  AdminSignInRecoveryCodes,
} from '~/features/admin';
import { fetchFailure, type ApiFailure } from '~/core/api/api-errors';
import { computed, ref } from 'vue';
import { useHead, useI18n, useRouter } from '#imports';
import SharedBrandMark from '~/shared/components/brand-mark.vue';
import SharedLanguageSwitcher from '~/shared/components/language-switcher.vue';
import { useTitleTemplate } from '~/shared/composables/use-title-template';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '~/shared/ui/card';

/**
 * Admin sign-in (ACC-81, ACC-82): email + password, then an authenticator or
 * recovery code. The first sign-in enrols the authenticator from the
 * otpauth QR and shows the recovery codes once.
 */
const { t } = useI18n();
const props = defineProps<{ redirect?: string }>();

const router = useRouter();
const errorMessage = useAdminErrorMessage();

useTitleTemplate(() => t('admin.consoleName'));
useHead({
  title: () => t('admin.signIn.title'),
  htmlAttrs: { class: 'theme-admin' },
  meta: [{ name: 'robots', content: 'noindex' }],
});

type Step = 'credentials' | 'totp' | 'enrol' | 'recovery';
const step = ref<Step>('credentials');
const challengeId = ref<string | null>(null);
const setup = ref<AdminTotpSetup | null>(null);
const recoveryCodes = ref<string[]>([]);
const busy = ref(false);
const failure = ref<ApiFailure | null>(null);

const subtitle = computed(() => t(`admin.signIn.steps.${step.value}`));

/** Only console paths are honoured as `redirect`. */
function destination(): string {
  const redirect = props.redirect;
  return typeof redirect === 'string' && redirect.startsWith('/admin') && redirect !== ROUTES.admin.signIn
    ? redirect
    : ROUTES.admin.dashboard;
}

async function run(task: () => Promise<void>) {
  busy.value = true;
  failure.value = null;
  try {
    await task();
  } catch (error) {
    failure.value = fetchFailure(error);
    // The 5-minute challenge is gone: start over from the password.
    if (failure.value.code === ErrorCode.CHALLENGE_EXPIRED) restart(false);
  } finally {
    busy.value = false;
  }
}

function restart(clearFailure = true) {
  step.value = 'credentials';
  challengeId.value = null;
  setup.value = null;
  if (clearFailure) failure.value = null;
}

const submitCredentials = (email: string, password: string) =>
  run(async () => {
    const challenge = await adminSignIn(email, password);
    challengeId.value = challenge.challengeId;
    if (challenge.totpSetupRequired) {
      setup.value = await adminTotpSetup(challenge.challengeId);
      step.value = 'enrol';
    } else {
      step.value = 'totp';
    }
  });

const submitCode = (code: string) =>
  run(async () => {
    const enrolling = step.value === 'enrol';
    const codes = await adminVerifyTotp(enrolling ? 'confirm' : 'verify', challengeId.value!, code);
    if (enrolling && codes?.length) {
      recoveryCodes.value = codes;
      step.value = 'recovery';
      return;
    }
    await router.replace(destination());
  });

const finish = () => router.replace(destination());
</script>

<template>
  <div class="theme-admin flex min-h-[100dvh] items-center justify-center bg-muted/30 px-4 py-10">
    <Card class="w-full max-w-sm">
      <CardHeader class="items-center text-center">
        <span
          class="mx-auto flex size-10 items-center justify-center rounded-lg bg-primary p-2 text-primary-foreground"
        >
          <SharedBrandMark class="size-full" />
        </span>
        <CardTitle class="text-lg">{{ $t('admin.consoleName') }}</CardTitle>
        <CardDescription>{{ subtitle }}</CardDescription>
      </CardHeader>
      <CardContent>
        <AdminSignInCredentialsStep
          v-if="step === 'credentials'"
          :busy="busy"
          :error="errorMessage(failure)"
          @submit="submitCredentials"
        />
        <AdminSignInCodeForm
          v-else-if="step === 'totp'"
          allow-recovery
          :busy="busy"
          :error="errorMessage(failure)"
          :submit-label="$t('admin.signIn.verify')"
          @submit="submitCode"
          @back="restart()"
        />
        <AdminSignInEnrolStep
          v-else-if="step === 'enrol' && setup"
          :setup="setup"
          :busy="busy"
          :error="errorMessage(failure)"
          @submit="submitCode"
          @back="restart()"
        />
        <AdminSignInRecoveryCodes v-else-if="step === 'recovery'" :codes="recoveryCodes" @done="finish" />
      </CardContent>
      <CardFooter class="justify-center">
        <SharedLanguageSwitcher />
      </CardFooter>
    </Card>
  </div>
</template>
