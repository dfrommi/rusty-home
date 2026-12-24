"""Remove only the retired ceiling fans from both histories. Stop the app and back up first."""

import argparse
import sqlite3
from contextlib import closing
from pathlib import Path


SERIES = (
    ("device_state", "fan_activity", "bedroom_ceiling_fan"),
    ("device_state", "fan_activity", "living_room_ceiling_fan"),
    ("device_state", "fan_speed", "living_room_ceiling_fan"),
    ("home_state", "fan_activity", "bedroom_ceiling_fan"),
    ("home_state", "fan_activity", "living_room_ceiling_fan"),
)


def remove_ceiling_fans(db, apply=False):
    db.execute("PRAGMA foreign_keys=ON")
    counts = {}
    with db:
        db.execute("BEGIN IMMEDIATE" if apply else "BEGIN")
        for dataset, channel, name in SERIES:
            tag = db.execute(
                f"SELECT id FROM {dataset}_tag WHERE channel=? AND name=?", (channel, name)
            ).fetchone()
            series = (dataset, channel, name)
            status = db.execute(
                "SELECT active FROM series_catalog WHERE dataset=? AND channel=? AND name=?", series
            ).fetchone()
            if tag is None and status is None:
                continue
            if status != (0,) or tag is None:
                raise ValueError(f"Expected a retired tag with a matching catalog entry: {series}")
            counts[series] = db.execute(f"SELECT count(*) FROM {dataset} WHERE tag_id=?", tag).fetchone()[0]
            if apply:
                db.execute(f"DELETE FROM {dataset} WHERE tag_id=?", tag)
                db.execute(f"DELETE FROM {dataset}_tag WHERE id=?", tag)
                db.execute("DELETE FROM series_catalog WHERE dataset=? AND channel=? AND name=?", series)
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--apply", action="store_true", help="delete the listed series instead of previewing")
    args = parser.parse_args()
    mode = "rw" if args.apply else "ro"
    with closing(sqlite3.connect(args.database.resolve().as_uri() + "?mode=" + mode, uri=True)) as db:
        counts = remove_ceiling_fans(db, args.apply)
        for series, count in counts.items():
            print("/".join(series), count)
        print("Deleted" if args.apply else "Would delete", sum(counts.values()), "readings in", len(counts), "series")
