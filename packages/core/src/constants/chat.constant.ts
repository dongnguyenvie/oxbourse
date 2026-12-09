/** Message limits the API enforces and the apps check before sending (chat.md). */
export const MESSAGE_LIMITS = {
  /** CHA-6: characters after trimming. */
  textMax: 1000,
  /** CHA-7. */
  photoMaxBytes: 10 * 1024 * 1024,
} as const;
