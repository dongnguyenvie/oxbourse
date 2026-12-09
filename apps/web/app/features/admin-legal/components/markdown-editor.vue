<script setup lang="ts">
import { renderMarkdown } from '~/features/legal';
import { computed } from 'vue';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';
import { Textarea } from '~/shared/ui/textarea';

/** Markdown source with a preview rendered exactly as the public legal pages render it (APP-9). */
defineProps<{ id?: string }>();
const content = defineModel<string>({ required: true });

const html = computed(() => renderMarkdown(content.value));
</script>

<template>
  <Tabs default-value="write" class="w-full">
    <TabsList>
      <TabsTrigger value="write">{{ $t('admin.legal.editor.write') }}</TabsTrigger>
      <TabsTrigger value="preview">{{ $t('admin.legal.editor.preview') }}</TabsTrigger>
    </TabsList>
    <TabsContent value="write">
      <Textarea
        :id="id"
        v-model="content"
        rows="20"
        class="font-mono text-sm"
        :placeholder="$t('admin.legal.editor.placeholder')"
      />
    </TabsContent>
    <TabsContent value="preview">
      <!-- eslint-disable-next-line vue/no-v-html -- renderMarkdown escapes the source; only whitelisted tags come out -->
      <div
        v-if="content.trim()"
        class="min-h-80 rounded-md border border-border p-4 text-sm leading-6 [&_a]:font-semibold [&_a]:text-primary [&_a]:underline [&_blockquote]:border-l-4 [&_blockquote]:border-border [&_blockquote]:pl-4 [&_blockquote]:text-muted-foreground [&_code]:rounded [&_code]:bg-muted [&_code]:px-1 [&_h1]:mt-6 [&_h1]:text-xl [&_h1]:font-bold [&_h2]:mt-6 [&_h2]:text-lg [&_h2]:font-bold [&_h3]:mt-4 [&_h3]:font-semibold [&_h4]:mt-4 [&_h4]:font-semibold [&_hr]:my-6 [&_hr]:border-border [&_li]:mt-1 [&_ol]:mt-3 [&_ol]:list-decimal [&_ol]:pl-6 [&_p]:mt-3 [&_ul]:mt-3 [&_ul]:list-disc [&_ul]:pl-6"
        v-html="html"
      />
      <p v-else class="min-h-80 rounded-md border border-border p-4 text-sm text-muted-foreground">
        {{ $t('admin.legal.editor.empty') }}
      </p>
    </TabsContent>
  </Tabs>
</template>
