const { hairlineWidth } = require('nativewind/theme');
const plugin = require('tailwindcss/plugin');
// Tailwind loads its config through jiti, which reads the TypeScript colour module (ENG-374).
const { COLORS, EMBER, PLUM, SCHEMES } = require('./src/shared/theme/colors.ts');

/** @type {import('tailwindcss').Config} */
module.exports = {
  content: ['./app/**/*.{ts,tsx}', './src/shared/**/*.{ts,tsx}', './src/features/**/*.{ts,tsx}'],
  presets: [require('nativewind/preset')],
  theme: {
    extend: {
      colors: {
        border: 'hsl(var(--border))',
        input: 'hsl(var(--input))',
        ring: 'hsl(var(--ring))',
        background: 'hsl(var(--background))',
        foreground: 'hsl(var(--foreground))',
        primary: { DEFAULT: 'hsl(var(--primary))', foreground: 'hsl(var(--primary-foreground))' },
        secondary: { DEFAULT: 'hsl(var(--secondary))', foreground: 'hsl(var(--secondary-foreground))' },
        destructive: { DEFAULT: 'hsl(var(--destructive))' },
        muted: { DEFAULT: 'hsl(var(--muted))', foreground: 'hsl(var(--muted-foreground))' },
        accent: { DEFAULT: 'hsl(var(--accent))', foreground: 'hsl(var(--accent-foreground))' },
        popover: { DEFAULT: 'hsl(var(--popover))', foreground: 'hsl(var(--popover-foreground))' },
        card: { DEFAULT: 'hsl(var(--card))', foreground: 'hsl(var(--card-foreground))' },
        // Ember & Plum (src/shared/theme/colors.ts)
        plum: PLUM,
        ember: EMBER,
        ink: SCHEMES.light.ink,
        canvas: SCHEMES.light.canvas,
        surface: { DEFAULT: 'hsl(var(--card))', 2: 'hsl(var(--muted))' },
        success: COLORS.success,
        danger: COLORS.danger,
        facebook: COLORS.facebook,
      },
      borderRadius: { xl: '32px', lg: '16px', md: '14px', sm: '10px', card: '24px' },
      fontFamily: {
        sans: ['PlusJakartaSans_400Regular'],
        display: ['Fraunces_700Bold'],
        'display-semibold': ['Fraunces_600SemiBold'],
        // The real italic face: iOS slanting the upright one lost stacked Vietnamese marks ("rồi" drawn as "rôi").
        'display-italic': ['Fraunces_700Bold_Italic'],
      },
      borderWidth: { hairline: hairlineWidth() },
    },
  },
  plugins: [
    require('tailwindcss-animate'),
    // React Native picks a font weight by family name, so each weight utility selects its Plus Jakarta Sans face.
    plugin(({ addUtilities }) => {
      addUtilities({
        '.font-normal': { fontFamily: 'PlusJakartaSans_400Regular' },
        '.font-medium': { fontFamily: 'PlusJakartaSans_500Medium' },
        '.font-semibold': { fontFamily: 'PlusJakartaSans_600SemiBold' },
        '.font-bold': { fontFamily: 'PlusJakartaSans_700Bold' },
        '.font-extrabold': { fontFamily: 'PlusJakartaSans_800ExtraBold' },
      });
    }),
  ],
};
