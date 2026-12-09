<script setup lang="ts">
import { useChatInbox } from '~/features/chat';
import { APP_NAV, ROUTES } from '~/core/navigation/routes';
import { APP_NAV_ICONS } from '~/core/navigation/nav-icons';
import { useRoute } from '#imports';
import { NuxtLink } from '#components';

// CHA-20: the unread badge on the Chat tab.
const chatUnread = useChatInbox().unreadLabel;

const route = useRoute();

function under(path: string) {
  return route.path === path || route.path.startsWith(`${path}/`);
}

/** The active tab is the one whose path the route sits under. */
function isActive(path: string) {
  return under(path);
}
</script>

<template>
  <nav
    class="fixed inset-x-0 bottom-0 z-(--z-sticky) border-t border-border bg-card pb-[env(safe-area-inset-bottom)]"
    :aria-label="$t('nav.app.label')"
  >
    <ul class="grid h-16 grid-cols-3">
      <li v-for="item in APP_NAV" :key="item.to">
        <NuxtLink
          :to="item.to"
          class="flex h-full flex-col items-center justify-center gap-0.5 text-2xs font-bold transition-colors"
          :class="isActive(item.to) ? 'text-primary' : 'text-muted-foreground hover:text-foreground'"
          :aria-current="isActive(item.to) ? 'page' : undefined"
        >
          <span class="relative">
            <component :is="APP_NAV_ICONS[item.icon]" class="size-6" />
            <span
              v-if="item.to === ROUTES.app.chats && chatUnread"
              class="absolute -right-3 -top-1.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-brand px-1 text-4xs font-extrabold text-white"
              :aria-label="$t('chat.unreadBadge', { count: chatUnread })"
            >
              {{ chatUnread }}
            </span>
          </span>
          <span>{{ $t(item.labelKey) }}</span>
        </NuxtLink>
      </li>
    </ul>
  </nav>
</template>
