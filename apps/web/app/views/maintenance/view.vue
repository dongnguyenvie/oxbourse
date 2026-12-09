<script setup lang="ts">
import { Wrench } from 'lucide-vue-next';
import { APP_ROUTES_PREFIX, ROUTES } from '~/core/navigation/routes';
import { fetchMaintenance, type MaintenanceState, usePublicSeo } from '~/features/marketing';
import { useSessionStore } from '~/core/session/session-store';
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { navigateTo, setInterval, useI18n } from '#imports';
import SharedEmptyState from '~/shared/components/empty-state.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Card } from '~/shared/ui/card';

const RETRY_MS = 30_000;

const props = defineProps<{ from?: unknown }>();

const { t, locale } = useI18n();
const fmt = useFormat();
const session = useSessionStore();

usePublicSeo(() => ({ title: t('maintenance.title'), description: t('maintenance.body'), noindex: true }));

const state = ref<MaintenanceState | null>(null);
const message = computed(
  () => (locale.value === 'vi' ? state.value?.messageVi : state.value?.messageEn) || t('maintenance.body'),
);
const endsAt = computed(() => fmt.dateTime(state.value?.endsAt));

// The member app comes back on its own: ask every 30 s and return when it is over.
async function check() {
  state.value = await fetchMaintenance();
  if (!state.value) {
    // WEB-12f: back to the app path the member was sent from; otherwise the app
    // for a signed-in member and the home page for anyone else.
    const from =
      typeof props.from === 'string' && props.from.startsWith(`${APP_ROUTES_PREFIX}/`) ? props.from : null;
    await navigateTo(from ?? (session.status === 'signedIn' ? ROUTES.app.home : ROUTES.public.home), {
      replace: true,
    });
  }
}

const timer = ref<ReturnType<typeof setInterval>>();
onMounted(() => {
  void check();
  timer.value = setInterval(check, RETRY_MS);
});
onUnmounted(() => clearInterval(timer.value));
</script>

<template>
  <section class="mx-auto w-full max-w-xl px-4 py-16 sm:px-6">
    <Card class="py-0">
      <SharedEmptyState :icon="Wrench" :title="$t('maintenance.title')" :description="message">
        <p v-if="endsAt" class="text-sm text-muted-foreground">
          {{ $t('maintenance.until', { date: endsAt }) }}
        </p>
      </SharedEmptyState>
    </Card>
  </section>
</template>
