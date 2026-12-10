-- The 15s candle interval of the binary chart (MKD-10, XUI-3).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "candles" DROP CONSTRAINT "candles_interval";
ALTER TABLE "candles" ADD CONSTRAINT "candles_interval"
    CHECK ("interval" IN ('15s', '1m', '5m', '15m', '1h', '4h', '1d'));
