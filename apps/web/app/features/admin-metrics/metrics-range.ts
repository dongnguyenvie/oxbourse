/** ADM-47 presets, in days ending yesterday. */
export const RANGE_PRESETS = [7, 30, 90] as const;

export type RangePreset = (typeof RANGE_PRESETS)[number] | 'custom';
