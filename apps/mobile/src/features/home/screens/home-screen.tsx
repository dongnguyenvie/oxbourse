import { ScrollView } from 'react-native';
import { useTranslation } from 'react-i18next';
import { useMe } from '@/features/onboarding';
import { Text } from '@/shared/ui/text';

/** The Home tab: the app's starting point, a greeting by first name until a fork replaces it. */
export function HomeScreen() {
  const { t } = useTranslation();
  const { me } = useMe();
  const name = me?.firstName;
  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-3 p-5 pb-12"
    >
      <Text className="text-2xl font-bold">
        {name ? t('home.home.greeting', { name }) : t('home.home.greetingAnonymous')}
      </Text>
      <Text className="text-muted-foreground">{t('home.home.subtitle')}</Text>
    </ScrollView>
  );
}
