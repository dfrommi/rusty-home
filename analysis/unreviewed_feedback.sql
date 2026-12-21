-- Run from the repository root. See analysis/README.md for the record format.
-- A missing directory and a valid first run both produce an empty glob.
SET VARIABLE records = CASE
    WHEN EXISTS (SELECT 1 FROM glob('analysis/README.md')) THEN 'analysis/*/investigation.md'
    ELSE error('Missing analysis/README.md. Run from the Rusty Home repository root, not the Parquet directory.')
END;

WITH lines AS (
    SELECT unnest(string_split(content, E'\n')) AS line
    FROM read_text(getvariable('records'))
), reviewed AS (
    SELECT unnest(regexp_extract_all(line, '#([0-9]+)', 1))::BIGINT AS id
    FROM lines
    WHERE starts_with(line, 'Feedback: ')
)
SELECT f.id, f.recorded_at, f.sender, f.text
FROM read_parquet(getenv('FEEDBACK_FILE')) AS f
ANTI JOIN reviewed USING (id)
ORDER BY f.recorded_at, f.id;
