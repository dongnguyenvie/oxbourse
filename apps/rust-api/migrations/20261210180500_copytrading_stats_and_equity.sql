-- Public stats and daily equity of lead portfolios (copy-trading.md CPY-4, CPY-8, CPY-40), OXB-9.5.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): `portfolio_id` is a bare uuid of this module's own
-- `copy_lead_portfolios`; neither table holds a member id. Money is integer minor units of USDT;
-- ratios are basis points.

-- copy_lead_equity_daily: the lead portfolio's equity at the last stats run of each UTC day; the
-- series MDD and ROI are computed on (CPY-4).
CREATE TABLE "copy_lead_equity_daily" (
    "portfolio_id" UUID NOT NULL,
    "day" DATE NOT NULL,
    "equity" BIGINT NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_lead_equity_daily_pkey" PRIMARY KEY ("portfolio_id", "day"),
    CONSTRAINT "copy_lead_equity_daily_portfolio_fkey" FOREIGN KEY ("portfolio_id")
        REFERENCES "copy_lead_portfolios" ("id") ON DELETE CASCADE,
    CONSTRAINT "copy_lead_equity_daily_equity" CHECK ("equity" >= 0)
);

-- copy_lead_stats: one row per portfolio and period (`7d`, `30d`, `90d`, `all`), rewritten every
-- 5 minutes by `copytrading.compute-stats` (CPY-8). `trading_days`, `aum` and `copiers` are the
-- same on the four rows of a portfolio. `mdd_bps` is the largest peak-to-trough fall of the daily
-- equity in the period, 0 to 10000.
CREATE TABLE "copy_lead_stats" (
    "portfolio_id" UUID NOT NULL,
    "period" TEXT NOT NULL,
    "roi_bps" BIGINT NOT NULL DEFAULT 0,
    "pnl" BIGINT NOT NULL DEFAULT 0,
    "mdd_bps" INTEGER NOT NULL DEFAULT 0,
    "win_rate_bps" INTEGER NOT NULL DEFAULT 0,
    "closed_trades" BIGINT NOT NULL DEFAULT 0,
    "aum" BIGINT NOT NULL DEFAULT 0,
    "copiers" INTEGER NOT NULL DEFAULT 0,
    "trading_days" INTEGER NOT NULL DEFAULT 0,
    "computed_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "copy_lead_stats_pkey" PRIMARY KEY ("portfolio_id", "period"),
    CONSTRAINT "copy_lead_stats_portfolio_fkey" FOREIGN KEY ("portfolio_id")
        REFERENCES "copy_lead_portfolios" ("id") ON DELETE CASCADE,
    CONSTRAINT "copy_lead_stats_period" CHECK ("period" IN ('7d', '30d', '90d', 'all')),
    CONSTRAINT "copy_lead_stats_mdd" CHECK ("mdd_bps" BETWEEN 0 AND 10000),
    CONSTRAINT "copy_lead_stats_win_rate" CHECK ("win_rate_bps" BETWEEN 0 AND 10000)
);
CREATE INDEX "copy_lead_stats_period_idx" ON "copy_lead_stats" ("period", "trading_days");
