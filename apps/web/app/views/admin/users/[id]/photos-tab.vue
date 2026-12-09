<script setup lang="ts">
import { ImageOff } from 'lucide-vue-next';
import { useAdminFormat } from '~/features/admin';
import type { AdminUserDetail } from '~/features/admin-users';
import { Card } from '~/shared/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '~/shared/ui/table';

/** Every photo of the member's gallery (ADM-17). */
defineProps<{ user: AdminUserDetail }>();

const { formatDateTime } = useAdminFormat();
</script>

<template>
  <Card class="py-0">
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>#</TableHead>
          <TableHead>{{ $t('admin.detail.photos.image') }}</TableHead>
          <TableHead>{{ $t('admin.detail.photos.uploaded') }}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        <TableRow v-if="user.photos.length === 0">
          <TableCell colspan="3" class="text-center text-muted-foreground">{{
            $t('admin.detail.none')
          }}</TableCell>
        </TableRow>
        <TableRow v-for="photo in user.photos" :key="photo.id" :class="{ 'opacity-50': photo.deletedAt }">
          <TableCell>{{ photo.position + 1 }}</TableCell>
          <TableCell>
            <a v-if="photo.url" :href="photo.url" target="_blank" rel="noopener noreferrer">
              <img :src="photo.url" alt="" class="h-20 w-16 rounded-md border object-cover" loading="lazy" />
            </a>
            <div
              v-else
              class="flex h-20 w-16 items-center justify-center rounded-md border bg-muted text-muted-foreground"
            >
              <ImageOff class="size-4" />
            </div>
            <p v-if="photo.deletedAt" class="mt-1 text-xs text-muted-foreground">
              {{ $t('admin.detail.photos.deleted') }}
            </p>
          </TableCell>
          <TableCell>{{ formatDateTime(photo.createdAt) }}</TableCell>
        </TableRow>
      </TableBody>
    </Table>
  </Card>
</template>
