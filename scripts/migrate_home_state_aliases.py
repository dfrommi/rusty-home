"""Merge 22 historical home-state aliases in an existing SQLite database.

Stop rusty-home and take a backup before using --apply. Without --apply this
only inspects the data. Open with mode=rw so SQLite can read WAL databases
without existing sidecar files, but never create a missing database.
"""

import argparse
import json
import math
import sqlite3
from collections import Counter
from contextlib import closing
from pathlib import Path


# Freeze the migration scope independently of future backfill changes.
def aliases():
    for old, room in (
        ("bedroom_window", "bedroom"),
        ("kitchen_window", "kitchen"),
        ("living_room_window_or_door", "living_room"),
        ("room_of_requirements_window", "room_of_requirements"),
    ):
        yield ("opened_area", old), ("opened", "room::" + room)
    for name in (
        "bathroom_thermostat",
        "bedroom_radiator_thermostat",
        "kitchen_radiator_thermostat",
        "living_room_radiator_thermostat_big",
        "living_room_radiator_thermostat_small",
        "room_of_requirements_thermostat",
    ):
        yield ("opened_area", name), ("opened", name)
    for name in (
        "bathroom",
        "bedroom",
        "kitchen",
        "living_room_big",
        "living_room_small",
        "room_of_requirements",
    ):
        yield ("set_point", name), ("set_point", "radiator::" + name)
        yield (
            ("target_heating_demand", "by_radiator_temperature::" + name),
            (
                "valve_opening",
                "target::" + name,
            ),
        )


def history(db, source, target):
    return db.execute(
        """SELECT id, tag_id, timestamp_us, value FROM home_state
           WHERE tag_id IN (?, ?) ORDER BY timestamp_us, id""",
        (source, target),
    )


def merge(db, old, source, target, apply, stats):
    expected = []
    duplicates = []
    previous = None
    for row_id, tag, timestamp, raw in history(db, source, target):
        value = json.loads(raw)
        if tag == source:
            stats["source rows"] += 1
        if old[0] == "opened_area":
            if tag == source and raw in ("0", "1"):
                value = bool(value)
                raw = json.dumps(value)
                stats["boolean conversions"] += 1
            if not isinstance(value, bool):
                raise ValueError(f"Expected boolean for {old} at row {row_id}")
        elif type(value) not in (int, float) or not math.isfinite(value):
            raise ValueError(f"Expected number for {old} at row {row_id}")
        if expected and timestamp == expected[-1][2] and value != previous:
            raise ValueError(f"Conflicting values for {old} at {timestamp}")
        if value == previous:
            duplicates.append((row_id,))
        else:
            expected.append((row_id, target, timestamp, raw))
        previous = value

    stats["tags merged"] += 1
    stats["repeated observations removed"] += len(duplicates)
    if not apply:
        return
    db.executemany("DELETE FROM home_state WHERE id = ?", duplicates)
    if old[0] == "opened_area":
        db.execute(
            """UPDATE home_state SET value = CASE value
               WHEN '0' THEN 'false' WHEN '1' THEN 'true' ELSE value END
               WHERE tag_id = ?""",
            (source,),
        )
    db.execute("UPDATE home_state SET tag_id = ? WHERE tag_id = ?", (target, source))
    if list(history(db, source, target)) != expected:
        raise ValueError(f"History verification failed for {old}")
    db.execute("DELETE FROM home_state_tag WHERE id = ?", (source,))
    db.execute(
        "DELETE FROM series_catalog WHERE dataset = 'home_state' AND channel = ? AND name = ?",
        old,
    )


def migrate(db, *, apply=False):
    stats = Counter()
    with db:
        db.execute("BEGIN IMMEDIATE" if apply else "BEGIN")
        tags = {
            (channel, name): (tag_id, active)
            for tag_id, channel, name, active in db.execute(
                """SELECT t.id, t.channel, t.name, c.active FROM home_state_tag t
                   LEFT JOIN series_catalog c ON c.dataset = 'home_state'
                   AND c.channel = t.channel AND c.name = t.name"""
            )
        }
        for old, new in aliases():
            if old not in tags:
                continue
            source, active = tags[old]
            if active != 0 or new not in tags or tags[new][1] is None:
                raise ValueError(
                    f"Expected retired source and catalogued destination: {old} -> {new}"
                )
            merge(db, old, source, tags[new][0], apply, stats)
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--apply", action="store_true", help="commit the migration")
    args = parser.parse_args()
    uri = args.database.resolve().as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        db.execute("PRAGMA foreign_keys = ON")
        if not args.apply:
            db.execute("PRAGMA query_only = ON")
        stats = migrate(db, apply=args.apply)
    print("Committed:" if args.apply else "Dry run:", dict(stats) or "no aliases found")


if __name__ == "__main__":
    main()
