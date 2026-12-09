<script setup lang="ts">
import { LegalDocumentType } from '@repo/core';
import { LegalDocumentView } from '~/features/legal';
</script>

<template>
  <LegalDocumentView :type="LegalDocumentType.PRIVACY" page-key="privacy" />
</template>
