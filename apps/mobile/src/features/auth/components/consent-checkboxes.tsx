import { Check } from 'lucide-react-native';
import { Pressable, View } from 'react-native';
import { Trans, useTranslation } from 'react-i18next';
import { Text } from '@/shared/ui/text';
import { cn } from '@/shared/utils/cn';
import { openLegal, type LegalDocument } from '@/features/legal';
import { COLORS } from '@/shared/theme/colors';

function Row({
  document,
  checked,
  onChange,
}: {
  document: Extract<LegalDocument, 'terms' | 'privacy'>;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  const { t } = useTranslation();
  return (
    <Pressable
      className="flex-row items-center gap-3"
      role="checkbox"
      aria-checked={checked}
      onPress={() => onChange(!checked)}
    >
      <View
        className={cn(
          'size-6 items-center justify-center rounded-md border-2 border-primary',
          checked && 'bg-primary',
        )}
      >
        {checked ? <Check size={16} color={COLORS.white} /> : null}
      </View>
      <Text className="flex-1">
        <Trans
          t={t}
          i18nKey={document === 'terms' ? 'auth.consent.acceptTerms' : 'auth.consent.acceptPrivacy'}
          components={{
            link: (
              <Text className="font-semibold text-primary underline" onPress={() => openLegal(document)} />
            ),
          }}
        />
      </Text>
    </Pressable>
  );
}

export function ConsentCheckboxes({
  terms,
  privacy,
  onChange,
}: {
  terms: boolean;
  privacy: boolean;
  onChange: (next: { terms: boolean; privacy: boolean }) => void;
}) {
  return (
    <View className="gap-4">
      <Row document="terms" checked={terms} onChange={(v) => onChange({ terms: v, privacy })} />
      <Row document="privacy" checked={privacy} onChange={(v) => onChange({ terms, privacy: v })} />
    </View>
  );
}
