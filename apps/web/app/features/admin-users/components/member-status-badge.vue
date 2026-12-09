<script setup lang="ts">
import type { MemberStatus } from '@repo/core';
import { MEMBER_STATUS_BADGE } from '../admin-users-status';
import { Badge } from '~/shared/ui/badge';

defineProps<{ status: MemberStatus }>();
</script>

<template>
  <Badge v-bind="MEMBER_STATUS_BADGE[status]">
    {{ $t(`admin.memberStatus.${status}`) }}
  </Badge>
</template>
