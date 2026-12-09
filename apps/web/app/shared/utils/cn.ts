import { type ClassValue, clsx } from 'clsx';
import { extendTailwindMerge } from 'tailwind-merge';

// Teach tailwind-merge the custom theme steps in assets/css/main.css, so
// `text-13` merges as a font size (not a colour) and `bg-photo-overlay` as a
// background image.
const twMerge = extendTailwindMerge({
  extend: {
    theme: { text: ['4xs', '3xs', '2xs', '13', '15', '26', '28'] },
    classGroups: { 'bg-image': ['bg-brand', 'bg-plum', 'bg-photo-overlay', 'bg-like-gradient'] },
  },
});

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
