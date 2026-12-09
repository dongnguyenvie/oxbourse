<script setup lang="ts">
import View from '~/views/admin/appeals/view.vue';
import { definePageMeta } from '#imports';

/**
 * Appeal queue (admin.md Screens, MOD-84..86): the member's message next to the
 * original action (reason, moderator note, who took it), the reports against
 * the member with links to their evidence, and the ban-list entry count.
 * Uphold or overturn with an internal note; overturning runs `restore`.
 */
definePageMeta({ layout: 'admin' });
</script>

<template>
  <View />
</template>
