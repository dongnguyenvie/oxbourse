# Third-party code

Oxbourse copies third-party source code only from MIT, Apache-2.0 or BSD projects (spec rule
OSS-3). Each copied file keeps its original licence header, and every source is listed below with
its source URL, the commit it was copied from and its licence. Sources under AGPL, LGPL, GPL, SSPL
or an unknown licence are studied for ideas only and are never copied.

Packages the project depends on are not copied into the repository. Their licences are
checked by the licence audit in `docs/go-public.md` (`cargo deny check licenses` for the Rust
workspace).

## Copied code

| Component | Path in this repo | Source URL | Commit | Licence |
|-----------|-------------------|------------|--------|---------|
| None yet  | -                 | -          | -      | -       |

## Dependencies with a notice to keep

| Package | Used in | Licence | Notice |
|---------|---------|---------|--------|
| `lightweight-charts` (TradingView) | `apps/web` chart feature (XUI-2) | Apache-2.0 | The chart keeps its `attributionLogo` (a TradingView link on the chart), as the licence's NOTICE requires. |
