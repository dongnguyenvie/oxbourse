<script setup lang="ts">
import { type OnboardingState, OnboardingNameStep } from '~/features/onboarding';

defineProps<{ state: OnboardingState; stepKey: string }>();
</script>

<template>
  <!-- One step today; keyed by step so a form starts from the saved values. -->
  <OnboardingNameStep :key="stepKey" :state="state" />
</template>
