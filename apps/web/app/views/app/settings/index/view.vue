<script setup lang="ts">
import { AuthProvider } from '@repo/core';
import { useSession } from '~/core/session/composables/use-session';
import { ArrowLeft } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { AuthStepUpDialog, useAuthMethods } from '~/features/auth';
import {
  useAccountSettings,
  usePasswordSettings,
  SettingsDeleteAccountDialog,
  SettingsEmailChangeDialog,
  SettingsPasswordDialog,
  SettingsSignOutEverywhereDialog,
} from '~/features/settings';
import AccountColumn from './account-column.vue';
import LinksColumn from './links-column.vue';
import { computed, onMounted, ref } from 'vue';
import { navigateTo, useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedLoadError from '~/shared/components/load-error.vue';
import { Button } from '~/shared/ui/button';

/**
 * Settings: links on the left, language and account on the
 * right from `lg` up; one column on phones.
 */
const { t } = useI18n();
useHead({ title: () => t('settings.title') });

const { signOut } = useSession();
const account = useAccountSettings();
const methods = useAuthMethods();
const password = usePasswordSettings();
const emailOpen = ref(false);
const passwordOpen = ref(false);
const deleteOpen = ref(false);
const signOutEverywhereOpen = ref(false);
const signingOut = ref(false);

async function loadAll() {
  await Promise.all([account.refresh(), password.refresh()]);
}
onMounted(loadAll);

const failed = computed(() => !!account.loadFailure.value);
const hasEmailIdentity = computed(
  () => !!account.account.value?.identities.some((i) => i.provider === AuthProvider.EMAIL),
);

async function onEmailChanged() {
  pushAlert(t('settings.email.changed'), { status: 'success' });
  await account.refresh();
}

function onPasswordSaved() {
  pushAlert(t('settings.password.saved'), { status: 'success' });
  void account.refresh();
}

async function signOutHere() {
  signingOut.value = true;
  await signOut();
  await navigateTo(ROUTES.auth.signIn, { replace: true });
}

async function signOutEverywhere() {
  signingOut.value = true;
  const failure = await account.signOutEverywhere();
  signingOut.value = false;
  if (failure) return;
  signOutEverywhereOpen.value = false;
  await navigateTo(ROUTES.auth.signIn, { replace: true });
}
</script>

<template>
  <div class="flex flex-col gap-6 px-4 py-6 md:px-8">
    <header class="flex items-center gap-3">
      <Button variant="ghost" size="icon" as-child>
        <NuxtLink :to="ROUTES.app.home" :aria-label="$t('nav.app.home')">
          <ArrowLeft class="size-5" />
        </NuxtLink>
      </Button>
      <h1 class="text-2xl font-extrabold">{{ $t('settings.title') }}</h1>
    </header>

    <SharedLoadError v-if="failed" @retry="loadAll" />

    <div v-else class="grid items-start gap-6 lg:grid-cols-2">
      <LinksColumn />

      <!-- QA-20: account plus the device / communication preferences on the right, so the columns end at about the same height -->
      <AccountColumn
        :account="account"
        :has-email-identity="hasEmailIdentity"
        :signing-out="signingOut"
        :email-code="methods.emailCode.value"
        :has-password="password.hasPassword.value"
        :password-enabled="methods.password.value"
        @edit-email="emailOpen = true"
        @edit-password="passwordOpen = true"
        @sign-out="signOutHere"
        @sign-out-everywhere="signOutEverywhereOpen = true"
        @delete-account="deleteOpen = true"
      />
    </div>

    <SettingsEmailChangeDialog
      v-model:open="emailOpen"
      :current-email="account.account.value?.me.email ?? null"
      :has-email-identity="hasEmailIdentity"
      @changed="onEmailChanged"
    />
    <SettingsPasswordDialog v-model:open="passwordOpen" :state="password" @saved="onPasswordSaved" />
    <SettingsSignOutEverywhereDialog
      v-model:open="signOutEverywhereOpen"
      :pending="signingOut"
      @confirm="signOutEverywhere"
    />
    <SettingsDeleteAccountDialog v-model:open="deleteOpen" :state="account" />
    <AuthStepUpDialog />
  </div>
</template>
