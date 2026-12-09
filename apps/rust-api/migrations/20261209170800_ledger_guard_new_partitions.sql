-- LED-4, LED-40: every partition gets its own BEFORE TRUNCATE guard (`<partition>_no_truncate`)
-- the moment ledger_ensure_partitions creates it, since a TRUNCATE of one partition does not fire
-- the parent's trigger. Replaces the function of 20261209170000 and guards the partitions that
-- already exist; the ledger.partition-maintenance guard pass stays as the safety net.
CREATE OR REPLACE FUNCTION "ledger_guard_partitions"() RETURNS INTEGER
LANGUAGE plpgsql AS $$
DECLARE
    part RECORD;
    n INTEGER := 0;
BEGIN
    FOR part IN
        SELECT c.oid::regclass AS name, c.relname AS rel
        FROM pg_inherits i
        JOIN pg_class c ON c.oid = i.inhrelid
        JOIN pg_class p ON p.oid = i.inhparent
        WHERE p.relname IN ('ledger_entries', 'ledger_postings')
          AND NOT EXISTS (
              SELECT 1 FROM pg_trigger t
              WHERE t.tgrelid = c.oid AND t.tgname = c.relname || '_no_truncate'
          )
    LOOP
        EXECUTE format(
            'CREATE TRIGGER %I BEFORE TRUNCATE ON %s FOR EACH STATEMENT EXECUTE FUNCTION "ledger_refuse_change"()',
            part.rel || '_no_truncate', part.name
        );
        n := n + 1;
    END LOOP;
    RETURN n;
END;
$$;

CREATE OR REPLACE FUNCTION "ledger_ensure_partitions"(months_ahead INTEGER) RETURNS VOID
LANGUAGE plpgsql AS $$
DECLARE
    m DATE := date_trunc('month', now() AT TIME ZONE 'UTC')::DATE;
    i INTEGER;
    lo TIMESTAMPTZ;
    hi TIMESTAMPTZ;
    t TEXT;
BEGIN
    FOR i IN 0..months_ahead LOOP
        lo := ((m + make_interval(months => i))::TIMESTAMP) AT TIME ZONE 'UTC';
        hi := ((m + make_interval(months => i + 1))::TIMESTAMP) AT TIME ZONE 'UTC';
        FOREACH t IN ARRAY ARRAY['ledger_entries', 'ledger_postings'] LOOP
            EXECUTE format(
                'CREATE TABLE IF NOT EXISTS %I PARTITION OF %I FOR VALUES FROM (%L) TO (%L)',
                t || '_' || to_char(lo AT TIME ZONE 'UTC', 'YYYYMM'), t, lo, hi
            );
        END LOOP;
    END LOOP;
    PERFORM "ledger_guard_partitions"();
END;
$$;

SELECT "ledger_guard_partitions"();
