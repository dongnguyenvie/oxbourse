<script setup lang="ts">
import { EMAIL_MAX_LENGTH, ErrorCode, MEMBER_PASSWORD_MIN_LENGTH } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import { EMAIL_PATTERN, normalizeEmail, passwordFits } from '../password-rules';
import { useAuthFailureMessage } from '../composables/use-auth-failure-message';
import { useMemberSignIn } from '../composables/use-member-sign-in';
import { computed, onMounted, ref, useTemplateRef } from 'vue';
import { Eye, EyeOff } from 'lucide-vue-next';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Tabs, TabsList, TabsTrigger } from '~/shared/ui/tabs';

/**
 * WEB-75: email + password, as "Sign in" or "Create account" (ACC-199, ACC-200). Signing up
 * sends the current consent like every sign-in (WEB-24) and checks the length first (ACC-198);
 * the API's refusals (`INVALID_CREDENTIALS`, `EMAIL_IN_USE`, …) show under the form.
 */
const props = defineProps<{ initialEmail?: string }>();

type Mode = 'signIn' | 'signUp';
const mode = ref<Mode>('signIn');
const email = ref(props.initialEmail ?? '');
const password = ref('');
const reveal = ref(false);
const localFailure = ref<ApiFailure | null>(null);
const { run, pending, failure: apiRefusal } = useMemberSignIn();
const failure = computed(() => localFailure.value ?? apiRefusal.value);
const message = useAuthFailureMessage(failure);

const form = useTemplateRef<HTMLFormElement>('form');
onMounted(() => form.value?.querySelector<HTMLInputElement>('input[type="email"]')?.focus());

function onMode(next: string | number) {
  mode.value = next === 'signUp' ? 'signUp' : 'signIn';
  localFailure.value = null;
  apiRefusal.value = null;
}

async function submit() {
  const address = normalizeEmail(email.value);
  if (!EMAIL_PATTERN.test(address) || address.length > EMAIL_MAX_LENGTH) {
    localFailure.value = apiFailure(ErrorCode.INVALID_EMAIL);
    return;
  }
  if (mode.value === 'signUp' && !passwordFits(password.value)) {
    localFailure.value = apiFailure(ErrorCode.WEAK_PASSWORD);
    return;
  }
  if (!password.value) {
    localFailure.value = apiFailure(ErrorCode.INVALID_CREDENTIALS);
    return;
  }
  localFailure.value = null;
  const failed = await run(mode.value === 'signUp' ? 'passwordSignUp' : 'password', {
    email: address,
    password: password.value,
  });
  if (failed) password.value = '';
}
</script>

<template>
  <form ref="form" class="flex flex-col" novalidate @submit.prevent="submit">
    <Tabs :model-value="mode" class="mb-4" @update:model-value="onMode">
      <TabsList class="w-full">
        <TabsTrigger value="signIn" class="flex-1">{{ $t('auth.password.signInTab') }}</TabsTrigger>
        <TabsTrigger value="signUp" class="flex-1">{{ $t('auth.password.signUpTab') }}</TabsTrigger>
      </TabsList>
    </Tabs>

    <Label for="password-email" class="mb-2 text-13 font-semibold">{{ $t('auth.email.label') }}</Label>
    <Input
      id="password-email"
      v-model="email"
      type="email"
      inputmode="email"
      autocomplete="email"
      :placeholder="$t('auth.email.placeholder')"
      :aria-invalid="!!message"
      aria-describedby="password-error"
    />

    <Label for="password-secret" class="mt-4 mb-2 text-13 font-semibold">{{
      $t('auth.password.label')
    }}</Label>
    <div class="relative">
      <Input
        id="password-secret"
        v-model="password"
        :type="reveal ? 'text' : 'password'"
        class="pr-10"
        :autocomplete="mode === 'signUp' ? 'new-password' : 'current-password'"
        :aria-invalid="!!message"
        aria-describedby="password-hint password-error"
      />
      <Button
        type="button"
        variant="ghost"
        size="icon"
        class="absolute top-1/2 right-1 size-8 -translate-y-1/2"
        :aria-label="reveal ? $t('auth.password.hide') : $t('auth.password.show')"
        :aria-pressed="reveal"
        @click="reveal = !reveal"
      >
        <EyeOff v-if="reveal" class="size-4" aria-hidden="true" />
        <Eye v-else class="size-4" aria-hidden="true" />
      </Button>
    </div>
    <p v-if="mode === 'signUp'" id="password-hint" class="mt-2 text-13 text-muted-foreground">
      {{ $t('auth.password.hint', { min: MEMBER_PASSWORD_MIN_LENGTH }) }}
    </p>

    <SharedFormError id="password-error" class="mt-2" :message="message" />
    <Button type="submit" variant="primary" size="lg" class="mt-3.5 w-full" :disabled="pending">
      <template v-if="pending">{{ $t('auth.password.working') }}</template>
      <template v-else>{{
        mode === 'signUp' ? $t('auth.password.signUp') : $t('auth.password.signIn')
      }}</template>
    </Button>
  </form>
</template>
