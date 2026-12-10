<script setup lang="ts">
import {
  type useAccountSettings,
  SettingsAnalyticsSetting,
  SettingsAppearanceSetting,
  SettingsLanguageSetting,
  SettingsMarketingEmailSetting,
  SettingsSessionsList,
  SettingsSignInMethods,
} from '~/features/settings';
import { Button } from '~/shared/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';
import { Separator } from '~/shared/ui/separator';
import { Skeleton } from '~/shared/ui/skeleton';

/** Settings, right column: account, device and communication preferences, sign out, delete. */
defineProps<{
  account: ReturnType<typeof useAccountSettings>;
  hasEmailIdentity: boolean;
  signingOut: boolean;
  /** WEB-76: the email change mails a code, so it is offered only while codes are on. */
  emailCode: boolean;
  /** `null` while unknown; WEB-76 offers "Set" or "Change". */
  hasPassword: boolean | null;
  /** AUTH_PASSWORD_ENABLED (ACC-197). */
  passwordEnabled: boolean;
}>();
const emit = defineEmits<{
  editEmail: [];
  editPassword: [];
  signOut: [];
  signOutEverywhere: [];
  deleteAccount: [];
}>();
</script>

<template>
  <div class="flex flex-col gap-6">
    <Card>
      <CardHeader>
        <CardTitle>{{ $t('settings.account.title') }}</CardTitle>
      </CardHeader>
      <CardContent v-if="account.account.value" class="flex flex-col gap-6">
        <section class="flex items-center justify-between gap-3">
          <div class="min-w-0">
            <p class="text-sm font-medium">{{ $t('settings.email.title') }}</p>
            <p class="truncate text-sm text-muted-foreground">
              {{ account.account.value.me.email ?? '—' }}
            </p>
          </div>
          <Button
            v-if="emailCode"
            variant="outline"
            size="sm"
            class="rounded-full"
            @click="emit('editEmail')"
          >
            {{ hasEmailIdentity ? $t('settings.email.change') : $t('settings.methods.addEmail') }}
          </Button>
        </section>

        <section v-if="passwordEnabled" class="flex items-center justify-between gap-3">
          <div class="min-w-0">
            <p class="text-sm font-medium">{{ $t('settings.password.title') }}</p>
            <p class="text-sm text-muted-foreground">
              {{ hasPassword ? $t('settings.password.isSet') : $t('settings.password.notSet') }}
            </p>
          </div>
          <Button
            variant="outline"
            size="sm"
            class="rounded-full"
            :disabled="hasPassword === null"
            @click="emit('editPassword')"
          >
            {{ hasPassword ? $t('settings.password.change') : $t('settings.password.set') }}
          </Button>
        </section>

        <section class="flex flex-col gap-2">
          <h3 class="text-sm font-medium">{{ $t('settings.methods.title') }}</h3>
          <SettingsSignInMethods :state="account" :email-code="emailCode" @add-email="emit('editEmail')" />
        </section>

        <section class="flex flex-col gap-2">
          <h3 class="text-sm font-medium">{{ $t('settings.sessions.title') }}</h3>
          <SettingsSessionsList :state="account" />
        </section>
      </CardContent>
      <CardContent v-else>
        <Skeleton class="h-40 w-full" />
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle>{{ $t('settings.language.title') }}</CardTitle>
      </CardHeader>
      <CardContent>
        <SettingsLanguageSetting />
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle>{{ $t('settings.appearance.title') }}</CardTitle>
      </CardHeader>
      <CardContent>
        <SettingsAppearanceSetting />
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle>{{ $t('settings.marketingEmail.title') }}</CardTitle>
      </CardHeader>
      <CardContent>
        <SettingsMarketingEmailSetting />
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle>{{ $t('settings.analytics.title') }}</CardTitle>
      </CardHeader>
      <CardContent>
        <SettingsAnalyticsSetting />
      </CardContent>
    </Card>

    <Card>
      <CardContent class="flex flex-col gap-2">
        <Button variant="outline" class="rounded-full" :disabled="signingOut" @click="emit('signOut')">
          {{ $t('settings.signOut') }}
        </Button>
        <Button
          variant="outline"
          class="rounded-full"
          :disabled="signingOut"
          @click="emit('signOutEverywhere')"
        >
          {{ $t('settings.signOutEverywhere') }}
        </Button>
        <p class="text-xs text-muted-foreground">{{ $t('settings.signOutEverywhereHint') }}</p>
        <Separator class="my-2" />
        <Button
          variant="ghost"
          class="rounded-full text-destructive hover:text-destructive"
          @click="emit('deleteAccount')"
        >
          {{ $t('settings.delete.button') }}
        </Button>
      </CardContent>
    </Card>
  </div>
</template>
