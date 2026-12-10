/**
 * Email design tokens: the Boilerplate neutral slate/indigo palette (token names kept) from
 * `apps/web/assets/css/main.css`, reduced to what mail needs. Plum is the
 * accent and the button fill (white on plum-600 passes AA; the rose → orange
 * brand gradient does not render reliably in mail clients).
 *
 * Values are literal hex rather than CSS variables on purpose: mail clients
 * strip `<style>` blocks and have no `var()` support worth relying on, so every
 * colour has to arrive inline.
 */
export const theme = {
  color: {
    paper: '#f8fafc',
    paperAlt: '#f1f5f9',
    card: '#ffffff',

    ink: '#0f172a',
    inkSoft: '#334155',
    inkFaint: '#64748b',

    line: '#e2e8f0',
    lineStrong: '#cbd5e1',

    brand: '#4f46e5',
    brandDeep: '#4338ca',
    brandSoft: '#eef2ff',

    gain: '#15803d',
    gainSoft: '#e6f4ea',
    warn: '#a16207',
    warnSoft: '#fdf3dc',
    loss: '#c81e4b',
    lossSoft: '#fde7ec',

    /** The logo band and mark (WSH-52). */
    logoTile: '#0b0e11',
    logoMark: '#f0b90b',
  },

  font: {
    /** The web app's Plus Jakarta Sans when the client has it, else the system UI face. */
    body: "'Plus Jakarta Sans', system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif",
    /** Figures line up in tables only with a tabular/mono face. */
    mono: "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace",
  },

  size: {
    container: 560,
    radius: 16,
  },
} as const;

export type Theme = typeof theme;
