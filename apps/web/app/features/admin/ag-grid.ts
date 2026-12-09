import {
  CellStyleModule,
  ClientSideRowModelModule,
  ModuleRegistry,
  RenderApiModule,
  RowStyleModule,
  ScrollApiModule,
  TooltipModule,
  themeQuartz,
} from 'ag-grid-community';

/**
 * One AG Grid setup for every admin table — theme, gridlines, modules —
 * so every data table reads as one product, and the module
 * list (kept deliberately small: AllCommunityModule minifies past 1 MB)
 * lives in exactly one place.
 */

/**
 * Admin theme on the Ember & Plum tokens (mockup section 06): header on
 * surface 2 with small extra-bold muted labels, plum-50 hover and selection,
 * plum accent, no outer border (the card around the grid draws it). Gridlines
 * stay on both axes: our cells are dense data, and without the lattice wide
 * tables lose their rows at a glance. Every value is a CSS variable, so dark
 * mode follows on its own.
 */
export const adminGridTheme = themeQuartz.withParams({
  accentColor: 'var(--primary)',
  backgroundColor: 'var(--card)',
  foregroundColor: 'var(--foreground)',
  textColor: 'var(--foreground)',
  headerBackgroundColor: 'var(--secondary)',
  headerTextColor: 'var(--muted-foreground)',
  headerFontWeight: 800,
  borderColor: 'var(--border)',
  wrapperBorder: false,
  wrapperBorderRadius: 0,
  fontFamily: 'inherit',
  // v36 defaults to 400; the page's own weight is what the tables were designed against.
  fontWeight: 'inherit',
  fontSize: 12,
  headerFontSize: 11,
  rowHoverColor: 'color-mix(in oklch, var(--accent) 60%, transparent)',
  selectedRowBackgroundColor: 'var(--accent)',
  columnBorder: true,
  rowBorder: true,
  headerColumnBorder: true,
});

let registered = false;

/**
 * Register once per app lifetime, however many grids mount. Required since
 * AG Grid v33 — no modules registered means a blank grid. Sorting, pinning,
 * header/cell components and grid events are core and need no module.
 */
export function registerAdminGridModules(): void {
  if (registered) return;
  registered = true;
  ModuleRegistry.registerModules([
    ClientSideRowModelModule,
    CellStyleModule,
    // `row-class` (clickable rows: users, reports, audit) needs it since v33.
    RowStyleModule,
    TooltipModule,
    RenderApiModule,
    ScrollApiModule,
  ]);

  // Dev only: a missing-module mistake becomes a console error naming the
  // module instead of a grid that silently renders nothing. The static-false
  // branch is dropped from production builds.
  if (import.meta.dev) {
    import('ag-grid-community').then(({ ValidationModule }) =>
      ModuleRegistry.registerModules([ValidationModule]),
    );
  }
}

// ── Cell renderer helpers ───────────────────────────────────────────────────
// Six tables were each hand-rolling the same defineComponent scaffold to put
// a Badge in a cell; the ceremony (and the `flex h-full items-center`
// vertical-centering trick) lives here once instead.

import { defineComponent, h, type PropType } from 'vue';
import Badge from '~/shared/ui/badge/Badge.vue';
import type { BadgeTone } from '~/shared/ui/badge';

export interface CellParams<T> {
  data?: T;
}

/** The one prop AG Grid hands a Vue cell renderer. */
export function cellProps<T>() {
  return { params: { type: Object as PropType<CellParams<T>>, required: true as const } };
}

/** One Badge, centred in its cell. `pick` returns null to render nothing. */
export function badgeCell<T>(
  pick: (row: T) => { label: string; variant?: string; tone?: BadgeTone; class?: string } | null,
) {
  return defineComponent({
    props: cellProps<T>(),
    setup: (props) => () => {
      const row = props.params.data;
      const badge = row ? pick(row) : null;
      if (!badge) return null;
      return h('div', { class: 'flex h-full items-center' }, [
        h(
          Badge,
          { variant: badge.variant as never, tone: badge.tone, class: badge.class },
          () => badge.label,
        ),
      ]);
    },
  });
}

/** A row of outline badges (policies, privileges); empty list renders a dash. */
export function badgeListCell<T>(pick: (row: T) => string[]) {
  return defineComponent({
    props: cellProps<T>(),
    setup: (props) => () => {
      const row = props.params.data;
      const labels = row ? pick(row) : [];
      if (labels.length === 0) {
        return h('div', { class: 'flex h-full items-center text-muted-foreground' }, '—');
      }
      return h(
        'div',
        { class: 'flex h-full flex-wrap items-center gap-1' },
        labels.map((label) => h(Badge, { variant: 'outline', key: label }, () => label)),
      );
    },
  });
}
