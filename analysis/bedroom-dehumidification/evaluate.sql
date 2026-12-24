-- Run after bedroom-wall-sensor/compare.sql in the same DuckDB session.
-- Use its fixed cutoff, complete runs and closed-window periods.
CREATE TEMP TABLE screened_periods AS
SELECT * FROM periods p WHERE NOT EXISTS (
    SELECT 1 FROM 'user_trigger.parquet' u
    WHERE u.trigger_json ILIKE '%bedroom_dehumidifier%'
      AND u.timestamp BETWEEN p.started - INTERVAL 1 HOUR AND p.stopped + INTERVAL 45 MINUTE
);

-- Match each temperature change with the nearest RH change on the same
-- device in the same phase. Tado-only dew point is not the controller input.
CREATE TEMP TABLE air AS
WITH values_by_phase AS (
    SELECT p.run_id, p.kind, d.name, d.channel, d.timestamp AS ts, d.value_number,
        CASE WHEN ts < p.started THEN 'baseline'
             WHEN ts BETWEEN greatest(p.started,p.stopped - INTERVAL 15 MINUTE) AND p.stopped THEN 'late'
             WHEN ts > p.stopped + INTERVAL 15 MINUTE THEN 'after' END AS phase
    FROM screened_periods p JOIN 'device_state/**/*.parquet' d
      ON d.timestamp BETWEEN p.started - INTERVAL 30 MINUTE AND p.stopped + INTERVAL 45 MINUTE
    WHERE d.field = 'value' AND d.channel IN ('temperature','relative_humidity') AND d.name IN ('bedroom_outer_wall','bedroom_tado')
), paired AS (
    SELECT run_id, kind, name, phase, t.ts, t.value_number AS temp, h.value_number AS rh,
           abs(epoch(t.ts-h.ts)) AS skew
    FROM values_by_phase t JOIN values_by_phase h USING (run_id,kind,name,phase)
    WHERE t.channel='temperature' AND h.channel='relative_humidity' AND skew <= 60
    QUALIFY row_number() OVER (PARTITION BY run_id,kind,name,phase ORDER BY t.ts DESC, skew, h.ts DESC) = 1
), vapor AS (
    SELECT *, 7.5*temp/(237.3+temp) + log10(rh/100) AS v FROM paired
)
SELECT *, 237.3*v/(7.5-v) AS dew FROM vapor;

CREATE TEMP TABLE response AS
SELECT run_id, kind, name, b.ts AS before_ts, l.ts AS late_ts,
       l.temp-b.temp AS warming, l.rh-b.rh AS rh_change, l.dew-b.dew AS drying,
       a.dew-b.dew AS residual
FROM air b JOIN air l USING (run_id,kind,name)
LEFT JOIN (SELECT * FROM air WHERE phase='after') a USING (run_id,kind,name)
WHERE b.phase='baseline' AND l.phase='late';

SELECT name, kind, count(*) AS n, round(median(warming),2) AS warming_c,
       round(median(rh_change),2) AS rh_points, round(median(drying),2) AS dew_change_c,
       countif(drying<0) AS lower, count(residual) AS followups,
       round(median(drying) FILTER (residual IS NOT NULL),2) AS late_subset_c,
       round(median(residual),2) AS after_c, countif(residual<0) AS still_lower
FROM response GROUP BY name, kind;

SELECT count(*) AS matched_runs, round(median(w.drying),2) AS wall_c, round(median(t.drying),2) AS tado_c,
       round(median(w.drying-t.drying),2) AS excess_c, countif(w.drying<t.drying) AS wall_fell_more,
       countif(greatest(abs(epoch(w.before_ts-t.before_ts)),abs(epoch(w.late_ts-t.late_ts)))<=300) AS close_pairs
FROM response w JOIN response t USING (run_id,kind)
WHERE w.kind='on' AND w.name='bedroom_outer_wall' AND t.name='bedroom_tado';

-- Recorded instantaneous margin, distinct from the smoothed risk flag.
CREATE TEMP TABLE margins AS
WITH history AS (
    SELECT timestamp AS ts, channel, name, value_number, value_boolean
    FROM 'home_state/**/*.parquet'
    WHERE timestamp >= TIMESTAMPTZ '2026-10-01 00:00:00+02' AND field='value'
      AND ((channel='temperature' AND name='bedroom_corner')
        OR (channel='dew_point' AND name='room::bedroom')
        OR (channel='risk_of_mould' AND name='bedroom'))
    QUALIFY row_number() OVER (PARTITION BY channel,name,timestamp ORDER BY id DESC)=1
), points AS (
    SELECT run_id, phase, CASE phase WHEN 'start' THEN started WHEN 'stop' THEN stopped
        ELSE stopped + INTERVAL 45 MINUTE END AS at_time
    FROM screened_periods CROSS JOIN (VALUES ('start'),('stop'),('after')) p(phase) WHERE kind='on'
)
SELECT p.*, p.at_time-d.ts AS dew_age, c.value_number-d.value_number AS margin, d.value_number AS dew, r.value_boolean AS risk
FROM points p ASOF JOIN (SELECT * FROM history WHERE channel='temperature') c ON p.at_time>=c.ts
ASOF JOIN (SELECT * FROM history WHERE channel='dew_point') d ON p.at_time>=d.ts
ASOF JOIN (SELECT * FROM history WHERE channel='risk_of_mould') r ON p.at_time>=r.ts
WHERE least(c.ts,d.ts) >= at_time-INTERVAL 30 MINUTE;

SELECT phase, count(*) AS n, round(median(margin),2) AS margin_k, countif(margin<3) AS below_3,
       countif(margin<=0) AS nonpositive, countif(risk) AS risk_flag,
       countif(risk AND margin<3 AND dew<10) AS below_stop_threshold
FROM margins GROUP BY phase;

-- Same start time and duration one day earlier, no recorded fan run.
SELECT name, count(*) AS pairs, round(median(x.drying-y.drying),2) AS paired_c,
       countif(x.drying<y.drying) AS greater_drop_on
FROM response x JOIN response y USING (run_id,name)
WHERE x.kind='on' AND y.kind='off' GROUP BY name;

-- Diagnose the fixed dew-point gate. A matching state is not a stop reason.
-- At follow-up recompute surface estimates with alternative thermal factors.
WITH room AS (
    SELECT timestamp AS ts, value_number AS temp FROM 'home_state/**/*.parquet'
    WHERE channel='temperature' AND name='room::bedroom' AND field='value'
    QUALIFY row_number() OVER (PARTITION BY timestamp ORDER BY id DESC)=1
), paired AS (
    SELECT s.run_id, s.at_time AS stopped, s.dew_age, a.margin, a.dew,
           (r.temp - (a.margin + a.dew))/0.45 AS implied_indoor_outdoor_gap
    FROM margins s JOIN margins a USING (run_id)
    ASOF JOIN room r ON a.at_time>=r.ts
    WHERE s.phase='stop' AND a.phase='after' AND s.risk AND s.margin<3 AND s.dew<10
      AND r.ts >= a.at_time-INTERVAL 30 MINUTE
)
SELECT count(*) AS n, count(DISTINCT run_id::DATE) AS days,
       countif(stopped-run_id<INTERVAL 30 MINUTE) AS short_runs, countif(dew_age<INTERVAL 1 MINUTE) AS recent_dew_changes,
       round(median(margin),2) AS median_k, countif(margin<=0) AS nonpositive,
       countif(margin<3) AS below_3, countif(dew>10.5) AS above_restart,
       countif(margin+0.10*implied_indoor_outdoor_gap<3) AS below_3_factor_065,
       countif(margin+0.15*implied_indoor_outdoor_gap<3) AS below_3_factor_070
FROM paired;
