"""Convert device_state REAL payloads to JSON TEXT. Stop the app and back up first."""

import argparse
import math
import sqlite3
from contextlib import closing
from datetime import datetime, timedelta, timezone
from pathlib import Path


EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)
FAN = {0: '"Off"', 2: '"Low"', 3: '"Medium"', 4: '"High"'}
FLOAT_TYPES = {"Watt", "Percent", "DegreeCelsius", "MicrogramsPerCubicMeter", "KiloWattHours", "HeatingUnit"}


def payload(kind, value):
    if not math.isfinite(value):
        raise ValueError("non-finite value")
    # Retired tags without a Rust type can have different encodings even in
    # the same channel (e.g. signed ceiling fan speeds). Preserve raw numbers.
    if kind is None or kind in FLOAT_TYPES:
        return repr(value)
    if kind == "bool" and value in (0, 1):
        return "true" if value else "false"
    if kind == "FanSpeed" and value in FAN:
        return FAN[value]
    if kind in ("AllergenIndexValue", "Lux") and value.is_integer() and -(2**63) <= value < 2**63:
        return str(int(value))
    if kind == "DateTime" and value.is_integer():
        stamp = EPOCH + timedelta(milliseconds=int(value))
        return '"' + stamp.isoformat(timespec="milliseconds") + '"'
    raise ValueError(f"unsupported {kind} value: {value}")


def migrate(db, apply=False):
    db.execute("PRAGMA foreign_keys=ON")
    with db:
        db.execute("BEGIN IMMEDIATE" if apply else "BEGIN")
        if db.execute("SELECT type FROM pragma_table_info('device_state') WHERE name='value'").fetchone() != ('REAL',):
            raise ValueError("expected a legacy REAL device_state.value column")
        objects = db.execute("SELECT name FROM sqlite_schema WHERE tbl_name='device_state' AND type IN ('index','trigger')").fetchall()
        if objects != [('device_state_tag_timestamp_id_idx',)]:
            raise ValueError(f"unexpected indexes or triggers: {objects}")
        types = {}
        for tag, kind, active in db.execute("""
            SELECT t.id, c.value_type, c.active FROM device_state_tag t
            LEFT JOIN series_catalog c ON c.dataset='device_state' AND c.channel=t.channel AND c.name=t.name
        """):
            if active is None or (active and kind is None):
                raise ValueError(f"missing catalog type for tag {tag}")
            types[tag] = kind

        def convert(row, tag, value):
            try:
                return payload(types[tag], value)
            except (KeyError, ValueError, OverflowError) as error:
                raise ValueError(f"row {row}, tag {tag}: {error}") from error

        if not apply:
            count = 0
            for row in db.execute("SELECT id, tag_id, value FROM device_state"):
                convert(*row)
                count += 1
            return count

        db.execute("""CREATE TABLE device_state_json (
            id INTEGER PRIMARY KEY,
            tag_id INTEGER NOT NULL REFERENCES device_state_tag(id),
            value TEXT NOT NULL,
            timestamp_us INTEGER NOT NULL
        ) STRICT""")
        rows = db.execute("SELECT id, tag_id, value, timestamp_us FROM device_state")
        count = db.executemany("INSERT INTO device_state_json VALUES (?, ?, ?, ?)",
                               ((row, tag, convert(row, tag, value), ts) for row, tag, value, ts in rows)).rowcount
        if count != db.execute("SELECT count(*) FROM device_state").fetchone()[0]:
            raise ValueError("row count mismatch")
        db.execute("DROP TABLE device_state")
        db.execute("ALTER TABLE device_state_json RENAME TO device_state")
        db.execute("CREATE INDEX device_state_tag_timestamp_id_idx ON device_state(tag_id, timestamp_us DESC, id DESC)")
        if db.execute("PRAGMA foreign_key_check(device_state)").fetchone():
            raise ValueError("invalid device_state foreign key")
        return count


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--apply", action="store_true", help="commit the migration instead of checking only")
    args = parser.parse_args()
    mode = "rw" if args.apply else "ro"
    with closing(sqlite3.connect(args.database.resolve().as_uri() + "?mode=" + mode, uri=True)) as db:
        print("Migrated" if args.apply else "Checked", migrate(db, args.apply), "device rows")
