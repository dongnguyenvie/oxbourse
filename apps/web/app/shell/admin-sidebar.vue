<script setup lang="ts">
import { ADMIN_NAV, ROUTES } from '~/core/navigation/routes';
import { ADMIN_NAV_ICONS } from '~/core/navigation/nav-icons';
import { useAdminPermissions } from '~/features/admin';
import { fetchQueueCounts, type QueueCounts, openReportCount } from '~/features/admin-queues';
import { computed, onMounted, ref, watch } from 'vue';
import { useRoute } from '#imports';
import { NuxtLink } from '#components';
import SharedAppLogo from '~/shared/components/app-logo.vue';

defineProps<{
  collapsed: boolean;
}>();

const route = useRoute();
const { can } = useAdminPermissions();

type NavItem = (typeof ADMIN_NAV)[number];
type Group = 'queues' | 'manage' | 'setup';

/** ADM-7a: the sidebar's groups (mockup section 06); the dashboard sits above them. */
const GROUP_OF: Partial<Record<NavItem['to'], Group>> = {
  [ROUTES.admin.reports]: 'queues',
  [ROUTES.admin.appeals]: 'queues',
  [ROUTES.admin.flags]: 'queues',
  [ROUTES.admin.users]: 'manage',
  [ROUTES.admin.banList]: 'manage',
  [ROUTES.admin.support]: 'manage',
  [ROUTES.admin.campaigns]: 'manage',
  [ROUTES.admin.metrics]: 'manage',
  [ROUTES.admin.audit]: 'manage',
  [ROUTES.admin.settings]: 'setup',
  [ROUTES.admin.legal]: 'setup',
  [ROUTES.admin.admins]: 'setup',
};
const GROUPS: Group[] = ['queues', 'manage', 'setup'];

/** Only the screens the admin's role can open (ADM-7). */
const items = computed(() => ADMIN_NAV.filter((item) => can(item.permission)));
const top = computed(() => items.value.filter((item) => !GROUP_OF[item.to]));
const groups = computed(() =>
  GROUPS.map((key) => ({ key, items: items.value.filter((item) => GROUP_OF[item.to] === key) })).filter(
    (group) => group.items.length,
  ),
);

/**
 * ADM-7a: open items per queue as a count pill, rose when it is urgent
 * (auto-hidden members waiting in reports, any open flag). Refetched on every
 * navigation, so a decided item drops off once the moderator moves on.
 */
const counts = ref<QueueCounts | null>(null);
async function loadCounts() {
  counts.value = await fetchQueueCounts();
}
onMounted(loadCounts);
watch(() => route.path, loadCounts);

function pill(path: string): { count: number; hot: boolean } | null {
  const value = counts.value;
  if (!value) return null;
  const entry = (() => {
    switch (path) {
      case ROUTES.admin.reports:
        return { count: openReportCount(value), hot: value.autoHidden > 0 };
      case ROUTES.admin.appeals:
        return { count: value.pendingAppeals, hot: false };
      case ROUTES.admin.flags:
        return { count: value.openFlags, hot: true };
      default:
        return null;
    }
  })();
  return entry && entry.count > 0 ? entry : null;
}

/** The dashboard is `/admin` itself, so only an exact match counts for it. */
function isActive(path: string) {
  if (path === ROUTES.admin.dashboard) return route.path === path;
  return route.path === path || route.path.startsWith(`${path}/`);
}
</script>

<template>
  <aside
    class="flex h-full flex-col border-r border-border bg-secondary text-foreground transition-all duration-200"
    :class="collapsed ? 'w-[60px]' : 'w-[232px]'"
  >
    <div class="flex h-14 shrink-0 items-center px-3.5">
      <SharedAppLogo :to="ROUTES.admin.dashboard" :compact="collapsed" :label="$t('admin.consoleName')" />
    </div>

    <nav class="flex-1 overflow-auto px-2.5 pb-4 pt-2" :aria-label="$t('nav.admin.label')">
      <template v-for="section in [{ key: null, items: top }, ...groups]" :key="section.key ?? 'top'">
        <p
          v-if="section.key"
          class="px-3 pb-1.5 pt-3.5 text-2xs font-extrabold uppercase tracking-[0.1em] text-muted-foreground"
          :class="{ 'sr-only': collapsed }"
        >
          {{ $t(`nav.admin.groups.${section.key}`) }}
        </p>
        <NuxtLink
          v-for="item in section.items"
          :key="item.to"
          :to="item.to"
          class="relative mb-0.5 flex items-center gap-3 rounded-[0.625rem] px-3 py-2 text-sm font-semibold transition-colors"
          :class="
            isActive(item.to)
              ? 'bg-card text-foreground shadow-sm'
              : 'text-soft-foreground hover:bg-card/60 hover:text-foreground'
          "
          :title="collapsed ? $t(item.labelKey) : undefined"
        >
          <component :is="ADMIN_NAV_ICONS[item.icon]" class="size-4 shrink-0" />
          <!-- sr-only rather than v-if: a collapsed icon-only link still needs
               an accessible name. -->
          <span :class="collapsed ? 'sr-only' : 'min-w-0 flex-1 truncate'">{{ $t(item.labelKey) }}</span>
          <template v-if="pill(item.to)">
            <span
              v-if="collapsed"
              class="absolute right-1.5 top-1.5 size-2 rounded-full"
              :class="pill(item.to)!.hot ? 'bg-destructive' : 'bg-primary'"
              aria-hidden="true"
            />
            <span
              v-else
              class="rounded-full px-2 py-0.5 text-2xs font-extrabold tabular-nums"
              :class="
                pill(item.to)!.hot
                  ? 'bg-destructive/12 text-destructive'
                  : 'bg-plum-50 text-accent-foreground'
              "
            >
              {{ pill(item.to)!.count }}
            </span>
          </template>
        </NuxtLink>
      </template>
    </nav>
  </aside>
</template>
