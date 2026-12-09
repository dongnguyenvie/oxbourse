import { config } from '@repo/eslint-config/base';
import pluginVue from 'eslint-plugin-vue';
import tseslint from 'typescript-eslint';
import vueParser from 'vue-eslint-parser';

/**
 * Lints the Nuxt app: the TypeScript files and the `.vue` single-file components.
 *
 * Components get only the quiet `eslint-plugin-vue` rules that back R6 (every
 * component tag is imported, nothing imported unused); `check-types` (vue-tsc)
 * stays the gate for component types. Web-only: the shared config carries no
 * Vue plugin.
 */
export default [
  ...config,
  {
    // Browser + Nuxt-runtime globals the base (node-oriented) config lacks.
    languageOptions: {
      globals: {
        console: 'readonly',
        window: 'readonly',
        document: 'readonly',
        navigator: 'readonly',
        localStorage: 'readonly',
        sessionStorage: 'readonly',
        fetch: 'readonly',
        URL: 'readonly',
        URLSearchParams: 'readonly',
        AbortController: 'readonly',
        setTimeout: 'readonly',
        clearTimeout: 'readonly',
        setInterval: 'readonly',
        clearInterval: 'readonly',
        requestAnimationFrame: 'readonly',
        IntersectionObserver: 'readonly',
        ResizeObserver: 'readonly',
        process: 'readonly',
      },
    },
  },
  {
    files: ['**/*.vue'],
    plugins: { vue: pluginVue },
    processor: pluginVue.processors['.vue'],
    languageOptions: {
      parser: vueParser,
      parserOptions: {
        parser: tseslint.parser,
        ecmaVersion: 'latest',
        sourceType: 'module',
        extraFileExtensions: ['.vue'],
      },
    },
    rules: {
      // vue-i18n's global `<i18n-t>` and Nuxt's `<NuxtPage>` / `<NuxtLayout>` in app.vue are the only globals.
      'vue/no-undef-components': ['error', { ignorePatterns: ['^i18n-t$', '^I18nT$'] }],
      'vue/no-unused-components': 'error',
      'vue/no-unused-vars': 'error',
      // vue-tsc resolves names in components; DOM globals are not listed for `.vue`.
      'no-undef': 'off',
    },
  },
  {
    ignores: ['.nuxt/**', '.output/**', 'node_modules/**'],
  },
];
