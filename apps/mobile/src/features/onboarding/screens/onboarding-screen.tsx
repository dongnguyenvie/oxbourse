import { FIRST_NAME_MAX, FIRST_NAME_PATTERN } from '@repo/core';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { Input } from '@/shared/ui/input';
import { Text } from '@/shared/ui/text';
import { OnboardingLayout } from '../components/onboarding-layout';
import { useMe } from '../hooks/use-me';
import { useOnboardingSave } from '../hooks/use-onboarding-save';
import { useSession } from '@/core/session';
import { errorMessage } from '@/core/api';

/** ACC-183: the one onboarding screen, a name field and "Continue"; the name is prefilled from the sign-in provider. */
export function OnboardingScreen() {
  const { t } = useTranslation();
  const { member, signOut } = useSession();
  const { me } = useMe();
  const [name, setName] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { saveName, pending } = useOnboardingSave();
  const value = name ?? me?.firstName ?? member?.name?.split(' ')[0] ?? '';
  const trimmed = value.normalize('NFC').trim().replace(/\s+/g, ' ');

  async function submit() {
    // ACC-181: 1 to FIRST_NAME_MAX characters (any script, diacritics included), spaces, `-` and `'`.
    if ([...trimmed].length > FIRST_NAME_MAX || !FIRST_NAME_PATTERN.test(trimmed)) {
      setError(t('onboarding.errors.INVALID_FIRST_NAME'));
      return;
    }
    setError(null);
    const result = await saveName(trimmed);
    if (!result.ok) setError(errorMessage(t, 'onboarding', result.error));
  }

  return (
    <OnboardingLayout
      title={t('onboarding.name.title')}
      subtitle={t('onboarding.name.subtitle')}
      error={error}
      action={{
        label: t('common.continue'),
        onPress: submit,
        disabled: trimmed.length === 0,
        loading: pending,
      }}
      footer={
        <Button variant="ghost" onPress={signOut}>
          <Text>{t('common.signOut')}</Text>
        </Button>
      }
    >
      <Input
        value={value}
        onChangeText={setName}
        placeholder={t('onboarding.name.placeholder')}
        textContentType="givenName"
        autoComplete="given-name"
        autoCapitalize="words"
        autoCorrect={false}
        maxLength={FIRST_NAME_MAX}
        autoFocus
        returnKeyType="done"
        onSubmitEditing={submit}
      />
      <Text className="text-sm text-muted-foreground">{t('onboarding.name.hint')}</Text>
    </OnboardingLayout>
  );
}
