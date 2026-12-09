import { Stack } from 'expo-router';
import { useTranslation } from 'react-i18next';
import type { LegalDocument } from '../documents';
import { LegalDocumentView } from '../components/legal-document-view';

/** Terms, Privacy or Community Guidelines in the app (APP-9); reachable signed in or out. */
export function LegalDocumentScreen({ document }: { document: LegalDocument }) {
  const { t } = useTranslation();
  return (
    <>
      <Stack.Screen options={{ title: t(`legal.titles.${document}`) }} />
      <LegalDocumentView document={document} />
    </>
  );
}
