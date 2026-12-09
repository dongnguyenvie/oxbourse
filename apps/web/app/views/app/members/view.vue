<script setup lang="ts">
import { useHead, useI18n } from '#imports';
import { MembersList } from '~/features/members';

/** The member directory with a Message button per member. */
const { t } = useI18n();

useHead({ title: () => t('app.members.title') });
</script>

<template>
  <section class="flex flex-col gap-4 px-4 py-6 md:px-8">
    <h1 class="text-2xl font-extrabold">{{ $t('app.members.title') }}</h1>
    <MembersList />
  </section>
</template>
