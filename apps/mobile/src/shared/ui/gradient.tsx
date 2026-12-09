import { LinearGradient, type LinearGradientProps } from 'expo-linear-gradient';
import { StyleSheet } from 'react-native';
import { GRADIENTS } from '@/shared/theme/colors';

/** Ember & Plum gradients; 135deg from top-left to bottom-right. */
const BRAND_GRADIENT_LOCATIONS = [0, 0.45, 1] as const;

type GradientFillProps = Omit<LinearGradientProps, 'colors'> & { kind?: 'brand' | 'plum' };

/** Absolute-fill gradient layer; place it first inside a rounded container so children render above it. */
function GradientFill({ kind = 'brand', style, ...props }: GradientFillProps) {
  return (
    <LinearGradient
      colors={kind === 'brand' ? GRADIENTS.brand : GRADIENTS.plus}
      locations={kind === 'brand' ? BRAND_GRADIENT_LOCATIONS : undefined}
      start={{ x: 0, y: 0 }}
      end={{ x: 1, y: 1 }}
      pointerEvents="none"
      style={[StyleSheet.absoluteFill, { borderRadius: 999 }, style]}
      {...props}
    />
  );
}

export { GradientFill };
