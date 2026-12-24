#!/usr/bin/env bash
set -Eeuo pipefail

# Export a Rusty Home SQLite snapshot to Parquet using the DuckDB CLI.
if [[ $# -lt 1 || $# -gt 2 || ! -f "$1" ]]; then
    printf 'Usage: %s PATH_TO_SQLITE_DATABASE [OUTPUT_DIRECTORY]\n' "$0" >&2
    exit 2
fi

source_db="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
quote="'"
source_sql="${source_db//$quote/$quote$quote}"
output="${2:-${HOME}/sqlite_backup}"
mkdir -p "$output"
stage="$(mktemp -d "$output/.export.XXXXXX")"
trap 'rm -rf "$stage"' EXIT

# Only publish after all queries succeed. Keep paths relative to the staging directory.
(
cd "$stage"
duckdb -no-agent -bail :memory: <<SQL
LOAD sqlite;
SET TimeZone = 'UTC';
ATTACH '$source_sql' AS src (TYPE sqlite, READ_ONLY);

COPY (
    SELECT dataset, channel, name, value_type, active::BOOLEAN AS active
    FROM src.series_catalog
    ORDER BY dataset, channel, name
) TO 'series_catalog.parquet' (FORMAT parquet, COMPRESSION zstd);

COPY (
    SELECT d.id, make_timestamptz(d.timestamp_us) AS timestamp,
           make_timestamptz(lead(d.timestamp_us) OVER (
               PARTITION BY d.tag_id ORDER BY d.timestamp_us, d.id
           )) AS next_timestamp,
           t.channel, t.name,
           -- Keep the numeric Parquet contract for both REAL and JSON snapshots.
           CASE WHEN json_type(payload) IN ('BIGINT','UBIGINT','DOUBLE','BOOLEAN') THEN payload::DOUBLE
                WHEN t.channel = 'completion_time' THEN epoch_ms(json_extract_string(payload, '$')::TIMESTAMPTZ)::DOUBLE
                WHEN t.channel = 'fan_activity' THEN CASE json_extract_string(payload, '$')
                    WHEN 'Off' THEN 0 WHEN 'Low' THEN 2 WHEN 'Medium' THEN 3 WHEN 'High' THEN 4
                    ELSE error('Unsupported fan speed at id ' || d.id) END
                ELSE error('Unsupported device_state payload at id ' || d.id) END AS value,
           year(timestamp) AS year, month(timestamp) AS month
    FROM (SELECT *, value::JSON AS payload FROM src.device_state) d JOIN src.device_state_tag t ON t.id = d.tag_id
    ORDER BY channel, name, timestamp, d.id
) TO 'device_state' (FORMAT parquet, COMPRESSION zstd, PARTITION_BY (year, month));

COPY (
    -- An optional field expires at the next whole payload, even when omitted there.
    WITH changes AS MATERIALIZED (
        SELECT id, tag_id, make_timestamptz(timestamp_us) AS timestamp,
               make_timestamptz(lead(timestamp_us) OVER (
                   PARTITION BY tag_id ORDER BY timestamp_us, id
               )) AS next_timestamp,
               value::JSON AS payload, json_type(payload) AS kind
        FROM src.home_state
    ), fields AS (
        SELECT id, tag_id, timestamp, next_timestamp, 'value' AS field, payload AS scalar, kind
        FROM changes WHERE kind <> 'OBJECT'
        UNION ALL
        SELECT c.id, c.tag_id, c.timestamp, c.next_timestamp, j.key, j.value, j.type
        FROM (SELECT * FROM changes WHERE kind = 'OBJECT') c
        LEFT JOIN LATERAL json_each(c.payload) j ON true
    )
    SELECT f.id, timestamp, next_timestamp, channel, name, field,
           CASE WHEN kind IN ('DOUBLE', 'BIGINT', 'UBIGINT') THEN scalar::DOUBLE
                WHEN kind IN ('BOOLEAN', 'VARCHAR') THEN NULL
                ELSE error('Unsupported home_state payload at id ' || f.id) END AS value_number,
           CASE WHEN kind = 'BOOLEAN' THEN scalar::BOOLEAN END AS value_boolean,
           CASE WHEN kind = 'VARCHAR' THEN json_extract_string(scalar, '$') END AS value_string,
           year(timestamp) AS year, month(timestamp) AS month
    FROM fields f JOIN src.home_state_tag t ON t.id = f.tag_id
    ORDER BY channel, name, timestamp, f.id, field
) TO 'home_state' (FORMAT parquet, COMPRESSION zstd, PARTITION_BY (year, month));

COPY (
    SELECT id, type, name, value, make_timestamptz(timestamp_us) AS timestamp,
           year_end::BOOLEAN AS year_end
    FROM src.energy_reading ORDER BY timestamp_us, id
) TO 'energy_reading.parquet' (FORMAT parquet, COMPRESSION zstd);

-- Older snapshots predate the feedback frontend. Keep the export schema stable.
SET VARIABLE feedback_source = CASE WHEN EXISTS (
    SELECT 1 FROM information_schema.tables WHERE table_catalog = 'src' AND table_name = 'feedback'
) THEN 'SELECT * FROM src.feedback'
  ELSE 'SELECT NULL::BIGINT AS id, NULL::BIGINT AS recorded_at_us, NULL::VARCHAR AS sender, NULL::VARCHAR AS text WHERE false' END;
COPY (
    SELECT id, make_timestamptz(recorded_at_us) AS recorded_at, sender, text
    FROM query(getvariable('feedback_source')) ORDER BY recorded_at_us, id
) TO 'feedback.parquet' (FORMAT parquet, COMPRESSION zstd);

COPY (
    SELECT id, make_timestamptz(timestamp_us) AS timestamp,
           json_extract_string(trigger, '$.type') AS trigger_type, trigger AS trigger_json,
           make_timestamptz(active_from_us) AS active_from,
           make_timestamptz(active_until_us) AS active_until, correlation_id
    FROM src.user_trigger ORDER BY timestamp_us, id
) TO 'user_trigger.parquet' (FORMAT parquet, COMPRESSION zstd);

COPY (
    SELECT source, item, make_timestamptz(last_seen_us) AS last_seen,
           marked_offline::BOOLEAN AS marked_offline,
           make_timestamptz(entry_updated_us) AS entry_updated, disabled::BOOLEAN AS disabled
    FROM src.item_availability
) TO 'item_availability.parquet' (FORMAT parquet, COMPRESSION zstd);
SQL
)

for dataset in device_state home_state; do
    # DuckDB may not create a partition directory for an empty table.
    mkdir -p "$stage/$dataset"
    if [[ -e "$output/$dataset" ]]; then
        mv "$output/$dataset" "$stage/old_$dataset"
    fi
    if ! mv "$stage/$dataset" "$output/$dataset"; then
        trap - EXIT
        printf 'Publication failed. Recover staged files from %s\n' "$stage" >&2
        exit 1
    fi
done
mv "$stage"/*.parquet "$output/"
printf 'Exported %s to %s\n' "$source_db" "$output"
