<script setup lang="ts">
import { LegalDocumentType } from '@repo/core';
import { LegalDocumentView } from '~/features/legal';
</script>

<template>
  <LegalDocumentView :type="LegalDocumentType.TERMS" page-key="terms" />
</template>
