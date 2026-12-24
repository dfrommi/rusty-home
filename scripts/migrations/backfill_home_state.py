"""Import VictoriaMetrics into a NEW, offline SQLite history, never the application DB.

Python 3.11+. Start is inclusive, end exclusive. Use UTC dates or ISO timestamps
with an offset. Incomplete historical modes are for analysis, not Rust restoration.
"""

import argparse
import gzip
import json
import os
import sqlite3
import sys
import urllib.parse
import urllib.request
from bisect import bisect_left
from collections import Counter, defaultdict
from datetime import UTC, datetime
from itertools import groupby, pairwise
from operator import itemgetter
from pathlib import Path


SCHEMA = """
CREATE TABLE home_state_tag (
    id INTEGER PRIMARY KEY,
    channel TEXT NOT NULL,
    name TEXT NOT NULL,
    UNIQUE (channel, name)
) STRICT;
CREATE TABLE home_state (
    id INTEGER PRIMARY KEY,
    tag_id INTEGER NOT NULL REFERENCES home_state_tag(id),
    timestamp_us INTEGER NOT NULL,
    value TEXT NOT NULL
) STRICT;
CREATE INDEX home_state_tag_timestamp_id_idx
    ON home_state (tag_id, timestamp_us DESC, id DESC);
"""

ROOMS = {"bathroom", "bedroom", "kitchen", "living_room", "room_of_requirements"}
RADIATORS = (ROOMS - {"living_room"}) | {"living_room_big", "living_room_small"}
OPENED_ROOMS = {
    "bedroom_window": "bedroom",
    "kitchen_window": "kitchen",
    "living_room_window_or_door": "living_room",
    "room_of_requirements_window": "room_of_requirements",
}
BOOLEAN = set(
    """cold_air_coming_in energy_saving heating_active heating_enabled heating_permitted
    heating_required is_running opened power_available presence resident
    risk_of_mould ventilation""".split()
)
DIRECTIONS = {
    2: "MustIncrease",
    1: "ShouldIncrease",
    0: "Hold",
    -1: "ShouldDecrease",
    -2: "MustDecrease",
    -4: "MustOff",
}
OLD_MODES = {
    -1: "Away",
    1: "Ventilation",
    2: "PostVentilation",
    10: "Sleep",
    11: "EnergySaving",
    12: "Comfort",
    13: "Manual",
}
ADJUSTMENTS = {
    "radiator": "radiator_temperature",
    "setpoint": "room_temperature",
    "radiator_in15_minutes": "radiator_temperature_in15_minutes",
    "setpoint_in15_minutes": "room_temperature_in15_minutes",
    "heating_demand": "combined",
}
MODES = {"target_heating_mode", "scheduled_heating_mode"}
DAY = 86_400_000


def timestamp(text):
    dt = datetime.fromisoformat(text)
    if dt.tzinfo is None:
        if len(text) != 10:
            raise ValueError("Specify a timestamp with UTC offset or a UTC date")
        dt = dt.replace(tzinfo=UTC)
    return int(dt.timestamp() * 1000)


# Use the radiator cutoffs in 96d7f84a's SetPointStateProvider, not commit dates.
OFFICE_TARGET_START = timestamp("2025-11-22T15:08:00Z")
OTHER_TARGET_START = timestamp("2025-12-21T18:00:00Z")

# These series contain mixed readings, even at some non-conflicting timestamps.
# Filter before deduplication so the first good value after the gap survives.
BAD_START = timestamp("2025-12-08T15:21:17.304Z")
BAD_END = timestamp("2025-12-08T20:51:21.668Z")
BAD_SERIES = {
    ("occupancy", "living_room_couch"),
    ("current_power_usage", "fridge"),
    ("dew_point", "bathroom_shower"),
    ("target_heating_mode", "heating_zone::living_room"),
    ("absolute_humidity", "bathroom_shower"),
    ("total_radiator_consumption", "living_room_big"),
    ("total_water_consumption", "kitchen_cold"),
    ("total_radiator_consumption_scaled", "living_room_big"),
    ("load", "thermostat::living_room_big"),
    ("automatic_temperature_increase", "living_room"),
    ("light_level", "living_room"),
    ("total_energy_consumption", "fridge"),
    ("raw_vendor_value", "ally_load_estimate::living_room_big"),
}


def iso(ms):
    return datetime.fromtimestamp(ms / 1000, UTC).isoformat(timespec="milliseconds")


def export(url, start, end):
    # VictoriaMetrics includes both endpoints and may split a series across lines.
    query = urllib.parse.urlencode(
        {
            "match[]": '{__name__!~"device_.*",__name__!=""}',
            "start": iso(start),
            "end": iso(end - 1),
            "max_rows_per_line": 10000,
        }
    )
    request = urllib.request.Request(
        url.rstrip("/") + "/api/v1/export?" + query, headers={"Accept-Encoding": "gzip"}
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        stream = response
        if response.headers.get("Content-Encoding") == "gzip":
            stream = gzip.GzipFile(fileobj=response)
        for line in stream:
            yield json.loads(line)


def tag(channel, name):
    # b4263e11 renamed room aggregates. The other OpenedArea variants were
    # single thermostat contacts moved from Opened in 1faf59ed.
    if channel == "opened_area":
        if name in OPENED_ROOMS:
            return "opened", "room::" + OPENED_ROOMS[name]
        if "thermostat" in name:
            return "opened", name
    # 1d39026e grouped scalar set points under Radiator. Bare heating_demand
    # also includes Danfoss PI demand, not just Sonoff valve opening.
    if channel == "set_point" and name in RADIATORS:
        name = "radiator::" + name
    # 8e6fdcbe, 1d39026e, d4c77ebf: room and heating-zone identifiers diverged.
    if channel == "powered":
        return "power_available", name
    if channel == "dew_point" and name == "room_of_requirement":
        name = "room_of_requirements"
    if channel in (
        "temperature",
        "absolute_humidity",
        "relative_humidity",
        "dew_point",
        "cold_air_coming_in",
        "temperature_change",
    ):
        if name in ROOMS:
            name = "room::" + name
        name = name.replace("heating_zone::", "room::").replace(
            "heating_zone_in15_minutes::", "room_in15_minutes::"
        )
    if channel == "target_heating_mode" and name in ROOMS:
        name = "heating_zone::" + name
    # 9fe8b432: distinguish device feedback, configured limits and control targets.
    kind, _, radiator = name.partition("::")
    if channel == "temperature" and kind == "radiator_external_temp_sensor":
        return channel, "thermostat_external::" + radiator
    if channel == "set_point" and kind in ("current", "target"):
        channel = "thermostat_set_point" if kind == "current" else "heating_set_point"
        return channel, "radiator::" + radiator
    if channel == "heating_demand" and kind in ("radiator", "barely_warm_surface"):
        field = "effective" if kind == "radiator" else "barely_warm"
        return "valve_opening", field + "::" + radiator
    if channel == "heating_demand_limit_max" and kind == "current":
        return "valve_opening", "configured::" + radiator
    # adcb1876 kept the combined demand calculation, not the parallel PID output.
    if channel == "target_heating_demand" and kind in (
        "by_radiator_temperature",
        "control_and_observe",
    ):
        return "valve_opening", "target::" + radiator
    if channel == "target_heating_adjustment" and kind in ADJUSTMENTS:
        return "valve_opening_adjustment", ADJUSTMENTS[kind] + "::" + radiator
    # Keep retired channels and items, including old scalar setpoints, distinct.
    return channel, name


def scalar(channel, value):
    if channel in BOOLEAN:
        return {0: False, 1: True}[value]
    if channel == "completion_time":
        return iso(round(value))
    if channel == "temperature_change":
        return {"per_hour": value}
    if channel == "valve_opening_adjustment":
        return DIRECTIONS[value]
    if channel == "fan_activity":
        if value == 0:
            return "Off"
        # Retired ceiling fans encoded direction in the sign.
        return {1: "Silent", 2: "Low", 3: "Medium", 4: "High", 5: "Turbo"}[abs(value)]
    if channel == "allergen_index":
        if int(value) != value:
            raise ValueError(value)
        return int(value)
    return value


def collect(lines, stats):
    series = defaultdict(list)
    for row in lines:
        labels = row["metric"]
        channel = labels["__name__"]
        name = labels.get("item") or labels["name"]
        stats["samples"] += len(row["timestamps"])
        if channel in (
            "temperature_change_1m",
            "temperature_change_10m",
            "temperature_change_15m",
        ):
            continue  # Same rate as temperature_change_1h, in a different unit.
        field = "value"
        if channel == "temperature_change_1h":
            channel = "temperature_change"
        elif channel in (
            "set_point_min",
            "set_point_max",
            "heating_set_point_min",
            "heating_set_point_max",
            "thermostat_set_point_min",
            "thermostat_set_point_max",
        ):
            channel, field = channel.rsplit("_", 1)
        key = tag(channel, name)
        points = zip(row["timestamps"], row["values"], strict=True)
        if key in BAD_SERIES:
            points = ((t, v) for t, v in points if not BAD_START <= t <= BAD_END)
        if "enum_variant" in labels:
            mode = labels["enum_variant"].title().replace("_", "")
            series[key, field].extend((t, mode) for t, v in points if v == 1)
        elif channel in MODES:
            series[key, field].extend((t, OLD_MODES[v]) for t, v in points)
        elif key[0] == "valve_opening_adjustment":
            for t, value in points:
                if value in DIRECTIONS:
                    series[key, field].append((t, value))
                else:
                    # Some January 2026 samples use -5, absent from the Rust mapping.
                    stats["unknown adjustments"] += 1
                    print(json.dumps([t, channel, name, value]), file=sys.stderr)
        else:
            series[key, field].extend(points)
    for points in series.values():
        points.sort(key=itemgetter(0))
        # Export order is not stable for conflicting samples in the same millisecond.
        if any(a[0] == b[0] for a, b in pairwise(points)):
            points[:] = resolve_ties(points, stats)
    return series


def resolve_ties(points, stats):
    for t, group in groupby(points, itemgetter(0)):
        values = {value for _, value in group}
        if len(values) == 1:
            yield t, values.pop()
        else:
            stats["ambiguous timestamps"] += 1


def nearby(points, t, tolerance, *, until=None):
    """Fields from one publication can straddle a millisecond boundary."""
    i = bisect_left(points, (t,))
    candidates = points[max(0, i - 1) : i + 1]
    if candidates:
        ts, value = min(candidates, key=lambda p: abs(p[0] - t))
        if abs(ts - t) <= tolerance and (until is None or ts < until):
            return value
    return None


def manual_temperature(series, zone, t, until):
    def lookup(channel, name, field, *, delayed=True):
        points = series.get(((channel, name), field), [])
        value = nearby(points, t, 100, until=until)
        if value is not None or not delayed:
            return value
        # Allow a delayed setpoint, but never cross the next mode transition.
        i = bisect_left(points, (t,))
        if i < len(points) and points[i][0] < until:
            return points[i][1]
        return None

    direct = lookup(
        "target_heating_mode_manual_temperature", zone, "value", delayed=False
    )
    if direct is not None:
        return direct
    target = lookup("heating_set_point", zone, "max")
    if target is not None:
        return target
    room = zone.removeprefix("heating_zone::")
    radiators = (
        ["living_room_big", "living_room_small"] if room == "living_room" else [room]
    )
    values = set()
    for radiator in radiators:
        name = "radiator::" + radiator
        target = lookup("heating_set_point", name, "max")
        cutoff = (
            OFFICE_TARGET_START
            if room == "room_of_requirements"
            else OTHER_TARGET_START
        )
        if target is None and t >= cutoff:
            target = lookup("set_point", name, "value")

        if target is not None:
            values.add(target)
    return values.pop() if len(values) == 1 else None


def modes(series, key, points):
    # Trigger IDs were never exported. Do not invent IDs or temperatures.
    for mode, group in groupby(points, itemgetter(1)):
        if mode != "Manual" or key[0] != "target_heating_mode":
            yield next(group)[0], {"mode": mode}
            continue
        active = list(group)
        end = bisect_left(points, (active[-1][0] + 1,))
        until = points[end][0] if end < len(points) else active[-1][0] + 60_001
        for t, _ in active:
            value = {"mode": mode}
            temp = manual_temperature(series, key[1], t, min(t + 60_001, until))
            # Before 9fe8b432, HeatingRequest::Off produced Manual(0°C).
            if temp == 0:
                value = {"mode": "Off"}
            elif temp is not None:
                value["temperature"] = temp
            yield t, value


def ranges(lower, upper, stats):
    # Pair bounds one-to-one. Never reuse a previous publication's upper bound.
    i = 0
    for t, low in lower:
        while i < len(upper) and upper[i][0] < t - 100:
            stats["unpaired ranges"] += 1
            i += 1
        if i == len(upper) or upper[i][0] > t + 100:
            stats["unpaired ranges"] += 1
            continue
        high = upper[i][1]
        i += 1
        if low > high:
            stats["invalid ranges"] += 1
            continue
        yield t, {"min": low, "max": high}
    stats["unpaired ranges"] += len(upper) - i


def changes(series, stats):
    for (key, field), points in series.items():
        channel, _ = key
        if field == "max" and (key, "min") not in series:
            stats["unpaired ranges"] += len(points)
        if field == "max" or channel == "target_heating_mode_manual_temperature":
            continue
        if field == "min":
            values = ranges(points, series.get((key, "max"), []), stats)
        elif channel in MODES:
            values = modes(series, key, points)
        else:
            # Convert only the first sample in each run, not every heartbeat.
            values = (
                (next(group)[0], scalar(channel, value))
                for value, group in groupby(points, itemgetter(1))
            )
        last = None
        for t, value in values:
            if last != value:
                last = value
                yield t, key, value


class History:
    def __init__(self, db):
        self.db = db
        self.ids = {}
        self.latest = {}
        db.executescript(SCHEMA)

    def append(self, rows):
        pending = []
        for t, key, value in sorted(rows, key=itemgetter(0)):
            if self.latest.get(key) == value:
                continue
            if key not in self.ids:
                self.ids[key] = self.db.execute(
                    "INSERT INTO home_state_tag(channel, name) VALUES (?, ?)", key
                ).lastrowid
            pending.append(
                (
                    self.ids[key],
                    t * 1000,
                    json.dumps(value, separators=(",", ":"), allow_nan=False),
                )
            )
            self.latest[key] = value
        with self.db:
            self.db.executemany(
                "INSERT INTO home_state(tag_id, timestamp_us, value) VALUES (?, ?, ?)",
                pending,
            )
        return len(pending)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--url", required=True)
    parser.add_argument("--start", type=timestamp, required=True)
    parser.add_argument("--end", type=timestamp, required=True)
    args = parser.parse_args()
    if args.start >= args.end:
        parser.error("start must precede end")
    os.close(os.open(args.output, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600))
    db = sqlite3.connect(args.output)
    try:
        history = History(db)
        stats = Counter()
        for start in range(args.start, args.end, DAY):
            end = min(start + DAY, args.end)
            series = collect(export(args.url, start, end), stats)
            stats["changes"] += history.append(changes(series, stats))
            del series
            print(iso(end), dict(stats), flush=True)
        print("Tags:", len(history.ids))
    finally:
        db.close()


if __name__ == "__main__":
    main()
