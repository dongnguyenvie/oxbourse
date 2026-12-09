<script setup lang="ts">
import { Apple, Mail, Phone } from 'lucide-vue-next';
import { AuthProvider } from '@repo/core';
import { useSocialProviders } from '~/features/auth';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { AccountSettingsState } from '../composables/use-account-settings';
import { useIdentityLinks } from '../composables/use-identity-links';
import { computed, onMounted, ref, watch } from 'vue';
import { useI18n } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';

/**
 * ACC-20..22, ACC-106: the linked identities with Unlink (refused for the last
 * one), and Link for Google / Apple / Facebook when not linked yet. Email is added or
 * changed through the email dialog (ACC-48).
 */
const props = defineProps<{ state: AccountSettingsState }>();
const emit = defineEmits<{ addEmail: []; addPhone: [] }>();

const { t } = useI18n();
const settingsError = useErrorMessage('settings');
const providers = useSocialProviders();
const { googleClientId, facebookAppId, appleServicesId, facebookReady } = providers;

const identities = computed(() => props.state.account.value?.identities ?? []);
const linked = (provider: AuthProvider) =>
  identities.value.find((identity) => identity.provider === provider);
const linkFailure = ref<ApiFailure | null>(null);
const message = computed(() => settingsError(linkFailure.value ?? props.state.failure.value));

const { linkGoogle, linkApple, linkFacebook, appleBusy, facebookBusy } = useIdentityLinks();

onMounted(async () => {
  linkFailure.value = await providers.loadFacebook();
});
const googleContainer = ref<HTMLElement | null>(null);

async function afterLink(failure: ApiFailure | null) {
  linkFailure.value = failure;
  if (!failure) await props.state.refresh();
}

watch(
  [googleContainer, () => !!linked(AuthProvider.GOOGLE)],
  async ([container, isLinked]) => {
    if (!container || isLinked || !googleClientId) return;
    linkFailure.value = await providers.mountGoogle(container, async (idToken) =>
      afterLink(await linkGoogle(idToken)),
    );
  },
  { flush: 'post' },
);

async function startApple() {
  linkFailure.value = null;
  const apple = await providers.appleToken();
  linkFailure.value = apple.failure;
  if (!apple.data) return;
  const { identityToken, rawNonce, authorizationCode } = apple.data;
  await afterLink(await linkApple({ identityToken, rawNonce, authorizationCode }));
}

async function startFacebook() {
  linkFailure.value = null;
  const facebook = await providers.facebookToken();
  linkFailure.value = facebook.failure;
  if (!facebook.data) return;
  await afterLink(await linkFacebook(facebook.data));
}

function label(provider: string) {
  return t(`settings.methods.providers.${provider}`);
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <ul class="flex flex-col divide-y divide-border rounded-lg border border-border">
      <li
        v-for="identity in identities"
        :key="identity.id"
        class="flex items-center justify-between gap-3 p-3"
      >
        <div class="min-w-0">
          <p class="flex items-center gap-2 text-sm font-medium">
            <Mail v-if="identity.provider === AuthProvider.EMAIL" class="size-4" />
            <Phone v-else-if="identity.provider === AuthProvider.PHONE" class="size-4" />
            <Apple v-else-if="identity.provider === AuthProvider.APPLE" class="size-4" />
            <span
              v-else-if="identity.provider === AuthProvider.FACEBOOK"
              class="flex size-4 items-center justify-center text-xs font-bold"
              >f</span
            >
            <span v-else class="flex size-4 items-center justify-center text-xs font-bold">G</span>
            {{ label(identity.provider) }}
          </p>
          <p v-if="identity.email" class="truncate text-xs text-muted-foreground">{{ identity.email }}</p>
          <p v-else-if="identity.phone" class="truncate text-xs text-muted-foreground">
            {{ identity.phone }}
          </p>
        </div>
        <Button
          variant="ghost"
          size="sm"
          :disabled="identities.length <= 1"
          :title="identities.length <= 1 ? $t('settings.errors.LAST_IDENTITY') : undefined"
          @click="state.unlinkIdentity(identity.id)"
        >
          {{ $t('settings.methods.unlink') }}
        </Button>
      </li>
    </ul>

    <div class="flex flex-col gap-2">
      <Button
        v-if="!linked(AuthProvider.EMAIL)"
        variant="outline"
        class="rounded-full"
        @click="emit('addEmail')"
      >
        <Mail class="size-4" />
        {{ $t('settings.methods.addEmail') }}
      </Button>
      <Button
        v-if="!linked(AuthProvider.PHONE)"
        variant="outline"
        class="rounded-full"
        @click="emit('addPhone')"
      >
        <Phone class="size-4" />
        {{ $t('settings.methods.addPhone') }}
      </Button>
      <div v-if="googleClientId && !linked(AuthProvider.GOOGLE)" class="flex min-h-11 justify-center">
        <div
          ref="googleContainer"
          class="flex w-full justify-center"
          :aria-label="$t('settings.methods.linkGoogle')"
        />
      </div>
      <Button
        v-if="appleServicesId && !linked(AuthProvider.APPLE)"
        variant="outline"
        class="rounded-full"
        :disabled="appleBusy"
        @click="startApple"
      >
        <Apple class="size-4" />
        {{ $t('settings.methods.linkApple') }}
      </Button>
      <Button
        v-if="facebookAppId && !linked(AuthProvider.FACEBOOK)"
        variant="outline"
        class="rounded-full"
        :disabled="facebookBusy || !facebookReady"
        @click="startFacebook"
      >
        <span class="flex size-4 items-center justify-center text-sm font-bold">f</span>
        {{ $t('settings.methods.linkFacebook') }}
      </Button>
    </div>

    <SharedFormError :message="message" />
  </div>
</template>
