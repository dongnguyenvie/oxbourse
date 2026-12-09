import { useState } from 'react';
import { ActivityIndicator, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { ConsentCheckboxes } from '../components/consent-checkboxes';
import { useAcceptConsent } from '../hooks/use-accept-consent';
import { ConsentChanges } from '@/features/legal';
import { useSession } from '@/core/session';
import { errorMessage } from '@/core/api';
import { COLORS } from '@/shared/theme/colors';

/** Shown while `needsConsent` (ACC-27, ACC-92): the API refuses other calls until accepted. */
export function ConsentScreen() {
  const { t } = useTranslation();
  const { signOut } = useSession();
  const [checked, setChecked] = useState({ terms: false, privacy: false });
  const [error, setError] = useState<string | null>(null);
  const { acceptConsent, pending } = useAcceptConsent();

  async function submit() {
    setError(null);
    const result = await acceptConsent();
    // On success the root layout moves on to onboarding or the tabs.
    if (!result.ok) setError(errorMessage(t, 'auth', result.error));
  }

  return (
    <SafeAreaView className="flex-1 bg-background">
      <ScrollView className="flex-1" contentContainerClassName="gap-6 px-6 pt-8 pb-4">
        <View className="gap-2">
          <Text className="font-display text-3xl">{t('auth.consent.updatedTitle')}</Text>
          <Text className="text-muted-foreground">{t('auth.consent.updatedSubtitle')}</Text>
        </View>
        <ConsentChanges />
        <ConsentCheckboxes terms={checked.terms} privacy={checked.privacy} onChange={setChecked} />
        {error ? <Text className="text-danger">{error}</Text> : null}
      </ScrollView>
      <View className="gap-2 px-6 pb-6">
        <Button
          variant="primary"
          size="lg"
          disabled={!checked.terms || !checked.privacy || pending}
          onPress={submit}
        >
          {pending ? <ActivityIndicator color={COLORS.white} /> : null}
          <Text>{t('auth.consent.submit')}</Text>
        </Button>
        <Button variant="ghost" onPress={signOut}>
          <Text>{t('common.signOut')}</Text>
        </Button>
      </View>
    </SafeAreaView>
  );
}
