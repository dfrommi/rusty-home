-- Run with sqlite3 -bail on the stopped application's database before upgrade.
BEGIN IMMEDIATE;
INSERT OR IGNORE INTO device_state_tag (channel, name) VALUES ('last_button_press', 'bedframe_off');

-- Keep the original triggers. Convert positive Unix microseconds to JSON RFC 3339
-- without passing fractional seconds through SQLite's millisecond date functions.
WITH presses AS (
    SELECT DISTINCT timestamp_us
    FROM user_trigger
    WHERE json_extract(trigger, '$.type') = 'remote'
      AND json_extract(trigger, '$.command') = 'bedframe_remote'
      AND json_extract(trigger, '$.data') IN ('single_off', 'hold_off', 'SingleOff', 'HoldOff')
)
INSERT INTO device_state (tag_id, value, timestamp_us)
SELECT tag.id,
       json_quote(strftime('%Y-%m-%dT%H:%M:%S', p.timestamp_us / 1000000, 'unixepoch')
                  || printf('.%06dZ', p.timestamp_us % 1000000)),
       p.timestamp_us
FROM presses p CROSS JOIN device_state_tag tag
WHERE tag.channel = 'last_button_press' AND tag.name = 'bedframe_off'
  AND NOT EXISTS (
      SELECT 1 FROM device_state d WHERE d.tag_id = tag.id AND d.timestamp_us = p.timestamp_us
  )
ORDER BY p.timestamp_us;
COMMIT;
