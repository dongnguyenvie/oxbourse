import { Section } from '@react-email/components';
import { theme } from '../theme';

/**
 * The Oxbourse mark as a 16 x 15 bitmap (WSH-52). Mail clients drop inline SVG and block images
 * until the reader allows them, so the mark is table cells. `#` is a gold cell, 2px square.
 */
const MARK = [
  '#..............#',
  '#..............#',
  '##............##',
  '##............##',
  '###..######..###',
  '.##############.',
  '..#####..#####..',
  '...###....###...',
  '...##......##...',
  '...####..####...',
  '...####..####...',
  '....###..###....',
  '....########....',
  '.....######.....',
  '.....######.....',
];

const CELL = 2;
const COLUMNS = 16;

/** A row as runs of equal cells, so it needs as few `<td>` as possible. */
const runs = (row: string) => row.match(/#+|\.+/g) ?? [];

function Mark() {
  return (
    <table
      role="presentation"
      aria-hidden="true"
      cellPadding={0}
      cellSpacing={0}
      style={{ borderCollapse: 'collapse', tableLayout: 'fixed', width: COLUMNS * CELL }}
    >
      <colgroup>
        {Array.from({ length: COLUMNS }, (_, i) => (
          <col key={i} width={CELL} style={{ width: CELL }} />
        ))}
      </colgroup>
      <tbody>
        {MARK.map((row, y) => (
          <tr key={y}>
            {runs(row).map((run, x) => (
              <td
                key={x}
                colSpan={run.length}
                height={CELL}
                style={{
                  height: CELL,
                  padding: 0,
                  fontSize: 0,
                  lineHeight: 0,
                  backgroundColor: run.startsWith('#') ? theme.color.logoMark : theme.color.logoTile,
                }}
              />
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The band at the top of every mail: the mark and the brand name, gold on near-black. */
export function BrandMasthead({ brand }: { brand: string }) {
  return (
    <Section style={{ padding: '16px 28px', backgroundColor: theme.color.logoTile }}>
      <table role="presentation" cellPadding={0} cellSpacing={0}>
        <tbody>
          <tr>
            <td style={{ verticalAlign: 'middle' }}>
              <Mark />
            </td>
            <td
              style={{
                verticalAlign: 'middle',
                paddingLeft: 10,
                fontSize: 20,
                lineHeight: '30px',
                fontWeight: 800,
                color: theme.color.logoMark,
              }}
            >
              {brand}
            </td>
          </tr>
        </tbody>
      </table>
    </Section>
  );
}
