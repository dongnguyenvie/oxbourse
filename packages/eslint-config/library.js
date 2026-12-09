import globals from 'globals';
import { config as baseConfig } from './base.js';

/**
 * A custom ESLint configuration for Node.js libraries.
 *
 * @type {import("eslint").Linter.Config[]}
 * */
export const libraryConfig = [
  ...baseConfig,
  {
    languageOptions: {
      // `env` is eslintrc-only; flat config rejects the key outright rather
      // than ignoring it, which took this preset from "lenient" to "unusable".
      globals: {
        ...globals.node,
      },
      parserOptions: {
        ecmaVersion: 'latest',
        sourceType: 'module',
      },
    },
    settings: {
      'import/resolver': {
        typescript: {
          project: './tsconfig.json',
        },
      },
    },
  },
  {
    ignores: ['.*.js', 'node_modules/', 'dist/'],
  },
];

export default libraryConfig;
