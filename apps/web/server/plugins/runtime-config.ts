import { assertRuntimeConfig } from '~/core/config/runtime-config';
import { defineNitroPlugin, useRuntimeConfig } from '#imports';

/** ENG-261: a missing or malformed config key stops the server at start. */
export default defineNitroPlugin(() => {
  assertRuntimeConfig(useRuntimeConfig());
});
