-- Stop the app, back up SQLite, then run: sqlite3 -bail DB < snake_case_enums.sql
-- Only rewrite known enum values. Preserve retired series and trigger IDs.
BEGIN IMMEDIATE;
CREATE TEMP TABLE enum_names (old TEXT PRIMARY KEY, new TEXT NOT NULL);
INSERT INTO enum_names VALUES
    ('Auto','auto'), ('Manual','manual'), ('Off','off'),
    ('LivingRoom','living_room'), ('Bedroom','bedroom'), ('Bathroom','bathroom'),
    ('Office','office'), ('Kitchen','kitchen'),
    ('Away','away'), ('BeforeAiring','before_airing'), ('Couch','couch'),
    ('Daytime','daytime'), ('Night','night'), ('Desk','desk'),
    ('EveningReadiness','evening_readiness'), ('PreparingForBed','preparing_for_bed'),
    ('Sleeping','sleeping'), ('None','none'), ('Sustained','sustained'), ('Bedtime','bedtime'),
    ('Start','start'), ('Increase','increase'), ('Hold','hold'), ('Decrease','decrease'), ('Stop','stop'),
    ('UpperBound','upper_bound'), ('Cooldown','cooldown'), ('RestartDelay','restart_delay'),
    ('LowerBound','lower_bound'), ('SustainedWarmth','sustained_warmth'), ('InBand','in_band'),
    ('Observing','observing'), ('PipeWarming','pipe_warming'), ('PanelWarm','panel_warm'),
    ('AirWarming','air_warming'), ('NearUpperBound','near_upper_bound'), ('OpeningLimit','opening_limit'),
    ('SingleOn','single_on'), ('SingleOff','single_off'), ('HoldOn','hold_on'), ('HoldOff','hold_off'),
    ('SingleDimUp','single_dim_up'), ('SingleDimDown','single_dim_down'),
    ('HoldDimUp','hold_dim_up'), ('HoldDimDown','hold_dim_down');

UPDATE home_state SET value = json_quote(new) FROM enum_names
WHERE tag_id IN (SELECT id FROM home_state_tag WHERE channel IN ('heating_action','heating_reason','panel_warmth_demand'))
  AND json_extract(value, '$') = old;

UPDATE home_state SET value = json_replace(value, '$.mode', new) FROM enum_names
WHERE tag_id IN (SELECT id FROM home_state_tag WHERE channel = 'heating_control_mode')
  AND json_extract(value, '$.mode') = old;

UPDATE home_state SET value = json_replace(value, '$.room', new) FROM enum_names
WHERE tag_id IN (SELECT id FROM home_state_tag WHERE channel = 'heating_scenario')
  AND json_extract(value, '$.room') = old;

UPDATE home_state SET value = json_replace(value, '$.scenario', new) FROM enum_names
WHERE tag_id IN (SELECT id FROM home_state_tag WHERE channel = 'heating_scenario')
  AND json_extract(value, '$.scenario') = old;

UPDATE user_trigger SET trigger = json_replace(trigger, '$.data', new) FROM enum_names
WHERE json_extract(trigger, '$.type') = 'remote'
  AND json_extract(trigger, '$.command') IN ('bedroom_door_remote','bedframe_remote')
  AND json_extract(trigger, '$.data') = old;
DROP TABLE enum_names;
COMMIT;
