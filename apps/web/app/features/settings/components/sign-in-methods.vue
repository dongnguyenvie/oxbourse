<script setup lang="ts">
import { Mail } from 'lucide-vue-next';
import { AuthProvider } from '@repo/core';
import { useSocialProviders } from '~/features/auth';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { AccountSettingsState } from '../composables/use-account-settings';
import { useIdentityLinks } from '../composables/use-identity-links';
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';

/**
 * ACC-20..22: the linked identities with Unlink (refused for the last
 * one), and Link for Google when not linked yet. Email is added or
 * changed through the email dialog (ACC-48), offered only while codes are on (ACC-197).
 */
const props = withDefaults(defineProps<{ state: AccountSettingsState; emailCode?: boolean }>(), {
  emailCode: true,
});
const emit = defineEmits<{ addEmail: [] }>();

const { t } = useI18n();
const settingsError = useErrorMessage('settings');
const providers = useSocialProviders();
const { googleClientId } = providers;

const identities = computed(() => props.state.account.value?.identities ?? []);
const linked = (provider: AuthProvider) =>
  identities.value.find((identity) => identity.provider === provider);
const linkFailure = ref<ApiFailure | null>(null);
const message = computed(() => settingsError(linkFailure.value ?? props.state.failure.value));

const { linkGoogle } = useIdentityLinks();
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
            <span v-else class="flex size-4 items-center justify-center text-xs font-bold">G</span>
            {{ label(identity.provider) }}
          </p>
          <p v-if="identity.email" class="truncate text-xs text-muted-foreground">{{ identity.email }}</p>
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
        v-if="emailCode && !linked(AuthProvider.EMAIL)"
        variant="outline"
        class="rounded-full"
        @click="emit('addEmail')"
      >
        <Mail class="size-4" />
        {{ $t('settings.methods.addEmail') }}
      </Button>
      <div v-if="googleClientId && !linked(AuthProvider.GOOGLE)" class="flex min-h-11 justify-center">
        <div
          ref="googleContainer"
          class="flex w-full justify-center"
          :aria-label="$t('settings.methods.linkGoogle')"
        />
      </div>
    </div>

    <SharedFormError :message="message" />
  </div>
</template>
