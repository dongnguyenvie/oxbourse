<script setup lang="ts">
import { KeyRound, LogOut } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { adminSignOut, useAdminSessionStore } from '~/features/admin';
import { computed } from 'vue';
import { useRouter } from '#imports';
import { NuxtLink } from '#components';
import { Button } from '~/shared/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';

const store = useAdminSessionStore();
const router = useRouter();

const admin = computed(() => store.admin);

const initials = computed(() => admin.value?.email.charAt(0).toUpperCase() || '?');

async function signOut() {
  await adminSignOut();
  await router.push(ROUTES.admin.signIn);
}
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button
        variant="ghost"
        class="flex h-auto items-center gap-2 rounded-md border border-border px-2.5 py-1.5"
      >
        <div
          class="flex size-6 items-center justify-center rounded-full bg-primary text-xs font-medium text-primary-foreground"
        >
          {{ initials }}
        </div>
        <span class="hidden text-sm font-medium sm:inline">{{ admin?.email ?? $t('admin.signedOut') }}</span>
      </Button>
    </DropdownMenuTrigger>

    <DropdownMenuContent align="end" class="w-60">
      <DropdownMenuLabel v-if="admin" class="font-normal">
        <p class="truncate text-sm font-medium">{{ admin.email }}</p>
        <p class="text-xs text-muted-foreground">{{ $t(`admin.roles.${admin.role.toLowerCase()}`) }}</p>
      </DropdownMenuLabel>
      <DropdownMenuSeparator v-if="admin" />
      <DropdownMenuItem as-child class="cursor-pointer">
        <NuxtLink :to="ROUTES.admin.account">
          <KeyRound class="mr-2 size-4" />
          {{ $t('admin.account.menu') }}
        </NuxtLink>
      </DropdownMenuItem>
      <DropdownMenuItem class="cursor-pointer text-destructive focus:text-destructive" @click="signOut">
        <LogOut class="mr-2 size-4" />
        {{ $t('auth.signOut') }}
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
