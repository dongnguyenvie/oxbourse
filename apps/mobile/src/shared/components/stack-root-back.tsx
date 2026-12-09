import { useRouter } from 'expo-router';
import { ChevronLeft } from 'lucide-react-native';
import { Pressable } from 'react-native';
import { useTranslation } from 'react-i18next';
import { routes } from '@/core/navigation/routes';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

/**
 * `headerLeft` for the first screen of a root-level stack (settings, safety, support, legal). The native back
 * button only pops inside its own stack, so the first screen has none; this one leaves the stack.
 */
export function StackRootBack() {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const router = useRouter();
  return (
    <Pressable
      onPress={() => (router.canGoBack() ? router.back() : router.replace(routes.root))}
      hitSlop={10}
      aria-label={t('common.back')}
    >
      <ChevronLeft size={28} color={colors.primary} />
    </Pressable>
  );
}
