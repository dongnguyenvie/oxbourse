import { useColorScheme } from 'react-native';
import { SCHEMES } from './colors';

export type ThemeColors = Record<keyof typeof SCHEMES.light, string>;

/** Scheme colours for props that take a colour (icons, SVG, native headers); class names follow the scheme on their own. */
export function useThemeColors(): ThemeColors {
  return useColorScheme() === 'dark' ? SCHEMES.dark : SCHEMES.light;
}
