/** PHO-1: a gallery holds 0–9 photos. PHO-2: accepted upload types, size and smallest side. */
export const PHOTO_LIMITS = {
  min: 0,
  max: 9,
  contentTypes: ['image/jpeg', 'image/png', 'image/webp', 'image/heic'],
  maxBytes: 10 * 1024 * 1024,
  minSidePx: 320,
} as const;
