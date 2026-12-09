import { Redirect, useLocalSearchParams } from 'expo-router';
import { isLegalDocument, LegalDocumentScreen } from '@/features/legal';
import { routes } from '@/core/navigation/routes';

export default function LegalDocumentRoute() {
  const { document } = useLocalSearchParams<{ document: string }>();
  if (!isLegalDocument(document)) return <Redirect href={routes.root} />;
  return <LegalDocumentScreen document={document} />;
}
