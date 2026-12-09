import { useThemeColors } from '@/shared/theme/use-theme-colors';

/**
 * `screenOptions` for every stack that shows a header (ENG-343): theme-primary tint, a back button
 * without its label, no hairline. A layout passes per-screen titles on `Stack.Screen`, never its own copy.
 */
export function useStackScreenOptions() {
  const colors = useThemeColors();
  return {
    headerTintColor: colors.primary,
    headerBackButtonDisplayMode: 'minimal',
    headerShadowVisible: false,
  } as const;
}
