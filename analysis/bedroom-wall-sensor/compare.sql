-- Run with DuckDB from the Parquet export directory. Device changes only.
SET TimeZone = 'Europe/Berlin';
CREATE TEMP TABLE readings AS
SELECT id, timestamp AS ts, name, value_number, value_boolean, value_string
FROM 'device_state/**/*.parquet'
WHERE field = 'value' AND timestamp >= TIMESTAMPTZ '2026-09-01 00:00:00+02'
  AND timestamp < TIMESTAMPTZ '2026-12-21 17:00:00+01'
  AND ((channel = 'temperature' AND name IN ('bedroom_outer_wall','bedroom_tado','bedroom'))
    OR (channel = 'opened' AND name = 'bedroom_window')
    OR (channel = 'fan_activity' AND name = 'bedroom_dehumidifier'))
QUALIFY row_number() OVER (PARTITION BY name, timestamp ORDER BY id DESC) = 1;

-- Keep speed changes inside one run. Require a recorded off before and after.
CREATE TEMP TABLE fan AS
WITH edges AS (
    SELECT ts, lower(value_string) <> 'off' AS running
    FROM readings WHERE name = 'bedroom_dehumidifier'
    QUALIFY running IS DISTINCT FROM lag(running) OVER (ORDER BY ts)
)
SELECT ts, running, lag(ts) OVER (ORDER BY ts) AS prior,
       lead(ts) OVER (ORDER BY ts) AS until
FROM edges;

CREATE TEMP TABLE runs AS
SELECT ts AS started, until AS stopped FROM fan
WHERE running AND prior IS NOT NULL AND until IS NOT NULL
  AND ts >= TIMESTAMPTZ '2026-11-01 00:00:00+01';

-- Compare the same clock interval one day earlier only if the fan stayed off.
-- Require closed bedroom window and no other runs from baseline through recovery.
CREATE TEMP TABLE periods AS
WITH candidates AS (
    SELECT started AS run_id, 'on' AS kind, started, stopped FROM runs
    UNION ALL
    SELECT started, 'off', started - INTERVAL 1 DAY, stopped - INTERVAL 1 DAY FROM runs
)
SELECT c.* FROM candidates c
ASOF JOIN (SELECT * FROM readings WHERE name = 'bedroom_window') w
    ON c.started - INTERVAL 30 MINUTE >= w.ts
WHERE NOT w.value_boolean AND w.ts >= c.started - INTERVAL 1 DAY
  AND NOT EXISTS (SELECT 1 FROM readings r WHERE r.name = 'bedroom_window' AND r.value_boolean
      AND r.ts BETWEEN c.started - INTERVAL 30 MINUTE AND c.stopped + INTERVAL 45 MINUTE)
  AND NOT EXISTS (SELECT 1 FROM fan f WHERE f.running AND (kind = 'off' OR f.ts <> c.started)
      AND f.ts <= c.stopped + INTERVAL 45 MINUTE
      AND (f.until IS NULL OR f.until > c.started - INTERVAL 30 MINUTE));

-- Require a distinct change per sensor in each phase, not stale carried values.
CREATE TEMP TABLE changes AS
WITH samples AS (
    SELECT run_id, kind, name,
        max(ts) FILTER (ts < started) AS before_ts,
        max(ts) FILTER (ts BETWEEN started AND stopped) AS late_ts,
        arg_max(value_number,ts) FILTER (ts < started) AS baseline,
        arg_max(value_number,ts) FILTER (ts >= greatest(started, stopped - INTERVAL 15 MINUTE) AND ts <= stopped) AS late,
        arg_max(value_number,ts) FILTER (ts > stopped + INTERVAL 15 MINUTE) AS recovery
    FROM periods JOIN readings ON ts BETWEEN started - INTERVAL 30 MINUTE AND stopped + INTERVAL 45 MINUTE
    WHERE name IN ('bedroom_outer_wall','bedroom_tado','bedroom')
    GROUP BY ALL
)
SELECT w.run_id, w.kind, r.name AS reference,
       greatest(abs(epoch(w.before_ts-r.before_ts)),abs(epoch(w.late_ts-r.late_ts))) AS skew_seconds,
       w.late - w.baseline AS wall_delta, r.late - r.baseline AS reference_delta,
       wall_delta - reference_delta AS excess,
       (w.recovery - w.baseline) - (r.recovery - r.baseline) AS remaining
FROM samples w JOIN samples r USING (run_id, kind)
WHERE w.name = 'bedroom_outer_wall' AND r.name <> w.name AND excess IS NOT NULL;

SELECT (SELECT count(*) FROM runs) AS complete_runs, kind, count(*) AS eligible FROM periods GROUP BY kind;
SELECT reference, count(*) AS n, count(DISTINCT run_id::DATE) AS days, round(median(wall_delta),2) AS wall_c,
       round(median(reference_delta),2) AS reference_c, countif(excess > 0) AS positive,
       quantile_cont(round(excess,3), [0.25, 0.5, 0.75]) AS excess_quartiles_c,
       count(remaining) AS follow_ups, round(median(excess) FILTER (remaining IS NOT NULL),2) AS late_subset_c,
       round(median(remaining),2) AS remaining_c
FROM changes WHERE kind = 'on' GROUP BY reference;
-- Sensitivity to asynchronous sensor changes.
SELECT reference, count(*) AS n, round(median(excess),2) AS excess_c
FROM changes WHERE kind = 'on' AND skew_seconds <= 300 GROUP BY reference;
SELECT a.reference, count(*) AS pairs, round(median(a.excess),2) AS on_c,
       round(median(b.excess),2) AS off_c, round(median(a.excess-b.excess),2) AS paired_difference_c,
       countif(a.excess > b.excess) AS higher_on
FROM changes a JOIN changes b USING (run_id, reference)
WHERE a.kind = 'on' AND b.kind = 'off' GROUP BY a.reference;
