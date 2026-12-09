/**
 * Ember & Plum (mockups/boilerplate-redesign.html, section 07): the only file that writes a colour value (ENG-374).
 * `tailwind.config.js` builds its colour tokens from it and `global.css` mirrors the scheme values as HSL, so keep
 * this file free of imports: Tailwind loads it in Node.
 */

export const PLUM = {
  50: '#EEF2FF',
  100: '#E0E7FF',
  300: '#A5B4FC',
  500: '#6366F1',
  600: '#4F46E5',
  700: '#4338CA',
  900: '#312E81',
} as const;
export const EMBER = { 400: '#94A3B8', 500: '#64748B', rose: '#475569', orange: '#334155' } as const;

/** Colours that mean the same in light and dark. */
export const COLORS = {
  white: '#FFFFFF',
  black: '#000000',
  success: '#10B981',
  danger: '#F43F5E',
  rose: EMBER.rose,
  orange: EMBER.orange,
  plum: PLUM[600],
  /** Drop shadow under floating buttons (ink, in both schemes). */
  shadow: '#0F172A',
  /** Dark base of photo scrims. */
  scrim: '#020617',
  /** Facebook's own button blue (brand guideline). */
  facebook: '#1877F2',
} as const;

/** Scheme colours for props that take a colour; read them with `useThemeColors()`. */
export const SCHEMES = {
  light: {
    primary: PLUM[600],
    /** Plum for icons and active states: plum 600 on light, plum 300 on dark. */
    accent: PLUM[600],
    ink: '#0F172A',
    ink2: '#334155',
    muted: '#64748B',
    line: '#E2E8F0',
    surface: '#FFFFFF',
    surface2: '#F1F5F9',
    canvas: '#F8FAFC',
  },
  dark: {
    primary: PLUM[500],
    accent: PLUM[300],
    ink: '#F1F5F9',
    ink2: '#CBD5E1',
    muted: '#94A3B8',
    line: '#334155',
    surface: '#0F172A',
    surface2: '#1E293B',
    canvas: '#0B1120',
  },
} as const;

export const GRADIENTS = {
  /** The ember brand fill (buttons, logo), 135deg. */
  brand: [EMBER.rose, EMBER[500], EMBER.orange],
  plus: [PLUM[600], '#818CF8'],
  platinum: [SCHEMES.dark.muted, SCHEMES.light.ink2],
  /** The call screen background. */
  call: [PLUM[900], SCHEMES.dark.canvas],
  /** Bottom of a photo card, under the name. */
  scrim: ['rgba(10,6,20,0)', 'rgba(10,6,20,0.85)'],
} as const;
