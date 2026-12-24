"""Normalize FanSpeed strings. Stop Rusty Home and back up SQLite before --apply."""

import argparse
import sqlite3
from pathlib import Path


SPEEDS = {"Off", "Low", "Medium", "High"}
# Only touch the series and trigger field that store FanSpeed.
FIELDS = {
    "device_state": ("value", "$", "tag_id IN (SELECT id FROM device_state_tag WHERE channel='fan_activity')"),
    "home_state": ("value", "$", "tag_id IN (SELECT id FROM home_state_tag WHERE channel='fan_activity')"),
    "user_trigger": ("trigger", "$.airflow", "json_extract(trigger, '$.type')='fan_speed'"),
}


def migrate(db, apply):
    db.execute("BEGIN IMMEDIATE" if apply else "BEGIN")
    for table, (column, path, predicate) in FIELDS.items():
        speed = f"json_extract({column}, '{path}')"
        query = f"SELECT {speed}, count(*) FROM {table} WHERE {predicate} GROUP BY 1"
        counts = dict(db.execute(query))
        unknown = counts.keys() - SPEEDS - {s.lower() for s in SPEEDS}
        if unknown:
            raise ValueError(f"{table}: unexpected fan speeds {unknown}")
        changes = sum(counts.get(s, 0) for s in SPEEDS)
        print(f"{table}: {changes} of {sum(counts.values())} rows to migrate")
        if not apply or not changes:
            continue
        result = db.execute(
            f"UPDATE {table} SET {column}=json_set({column}, '{path}', lower({speed})) "
            f"WHERE {predicate} AND {speed} <> lower({speed})"
        )
        expected = {s.lower(): counts.get(s, 0) + counts.get(s.lower(), 0) for s in SPEEDS}
        if result.rowcount != changes or dict(db.execute(query)) != {s: n for s, n in expected.items() if n}:
            raise RuntimeError(f"{table}: verification failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--apply", action="store_true", help="commit changes (default: read-only dry run)")
    args = parser.parse_args()
    mode = "rw" if args.apply else "ro"
    with sqlite3.connect(f"{args.database.resolve().as_uri()}?mode={mode}", uri=True) as db:
        migrate(db, args.apply)
