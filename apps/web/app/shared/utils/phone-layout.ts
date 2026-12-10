/** XUI-10, XUI-15: the width up to which a trade screen is laid out for a phone (its CSS matches). */
export const PHONE_MAX_WIDTH = 760;
export const PHONE_QUERY = `(max-width: ${PHONE_MAX_WIDTH}px)`;

/** How far down a drag on the sheet's handle has to travel to close it, in CSS pixels. */
export const SWIPE_CLOSE_PX = 60;

/** A drag from `startY` to `endY` that closes a bottom sheet. */
export function isCloseSwipe(startY: number, endY: number): boolean {
  return endY - startY >= SWIPE_CLOSE_PX;
}
