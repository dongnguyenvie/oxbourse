import type { Config } from 'jest';
import { config as baseConfig } from './base';

/**
 * For plain React library packages such as @repo/email: the same ts-jest
 * transform the base preset uses, widened to tsx.
 */
export const reactConfig = {
  ...baseConfig,
  rootDir: 'src',
  testRegex: '.*\\.spec\\.tsx?$',
  moduleFileExtensions: [...baseConfig.moduleFileExtensions, 'jsx', 'tsx'],
  transform: {
    '^.+\\.(t|j)sx?$': 'ts-jest',
  },
  collectCoverageFrom: ['**/*.(t|j)sx?'],
  coverageDirectory: '../coverage',
  testEnvironment: 'node',
} as const satisfies Config;
