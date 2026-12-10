/**
 * Email design tokens: the oxbourse palette of `apps/web/app/assets/css/main.css` (its light
 * theme), reduced to what mail needs. Gold is the accent and the button fill with dark text on it;
 * text in the accent hue is the dark gold, which passes AA on white.
 *
 * Values are literal hex rather than CSS variables on purpose: mail clients
 * strip `<style>` blocks and have no `var()` support worth relying on, so every
 * colour has to arrive inline.
 */
export const theme = {
  color: {
    paper: '#f5f5f5',
    paperAlt: '#fafafa',
    card: '#ffffff',

    ink: '#1e2329',
    inkSoft: '#474d57',
    inkFaint: '#5e6673',

    line: '#eaecef',
    lineStrong: '#b7bdc6',

    brand: '#f0b90b',
    onBrand: '#181a20',
    brandDeep: '#8c6500',
    brandSoft: '#fef6d8',

    gain: '#02865a',
    gainSoft: '#e6f6ef',
    warn: '#a35a00',
    warnSoft: '#fdf1e0',
    loss: '#cf304a',
    lossSoft: '#fdecee',

    /** The logo band and mark (WSH-52). */
    logoTile: '#0b0e11',
    logoMark: '#f0b90b',
  },

  font: {
    /** The web app's Inter when the client has it, else the system UI face. */
    body: "'Inter', system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif",
    /** Figures line up in tables only with a tabular/mono face. */
    mono: "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace",
  },

  size: {
    container: 560,
    radius: 8,
  },
} as const;

export type Theme = typeof theme;
