import { ActivityIndicator, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { Text } from '@/shared/ui/text';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import type { LegalDocument } from '../documents';
import { formatDate } from '@/shared/utils/format-date';
import { Markdown } from './markdown';
import { LoadError } from '@/shared/components/load-error';
import { useLegalDocument } from '../hooks/use-legal-document';

/** APP-9, APP-13: the API's document in the app language (English fallback), with its version and date. */
export function LegalDocumentView({ document }: { document: LegalDocument }) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const legal = useLegalDocument(document);
  const doc = legal.document;

  if (legal.loading) {
    return (
      <View className="flex-1 items-center justify-center bg-background">
        <ActivityIndicator color={colors.primary} />
      </View>
    );
  }
  if (legal.error) {
    return (
      <LoadError
        className="flex-1 bg-background"
        title={t('legal.error')}
        error={legal.error}
        ns="legal"
        onRetry={legal.reload}
      />
    );
  }
  if (!doc) {
    return (
      <View className="flex-1 items-center justify-center bg-background px-8">
        <Text className="text-center text-muted-foreground">{t('legal.unpublished')}</Text>
      </View>
    );
  }
  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-4 p-5 pb-12"
    >
      <Text className="text-xs text-muted-foreground">
        {t('legal.versionLine', { version: doc.version, date: formatDate(doc.publishedAt) })}
      </Text>
      <Markdown source={doc.content} />
    </ScrollView>
  );
}
