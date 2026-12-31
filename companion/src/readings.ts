export const radiators = [
  "Wohnzimmer (groß)",
  "Wohnzimmer (klein)",
  "Room of Requirements",
  "Küche",
  "Schlafzimmer",
  "Bad",
] as const;
export type Radiator = (typeof radiators)[number];

export const meters = new Map<string, Radiator>([
  ["0304961595", "Wohnzimmer (groß)"],
  ["0304961601", "Wohnzimmer (klein)"],
  ["0304961618", "Room of Requirements"],
  ["0304949685", "Küche"],
  ["0304961571", "Schlafzimmer"],
  ["0304961588", "Bad"],
]);

export function parseReading(text: string): string | undefined {
  const value = text.trim().replace(",", ".");
  if (/^\d+(\.\d+)?$/.test(value) && Number.isFinite(Number(value)))
    return value;
}

export function day(date = new Date()) {
  return date.toLocaleDateString("sv-SE", { timeZone: "Europe/Berlin" });
}

type ByRoom<T> = Partial<Record<Radiator, T>>;
export type Journal = {
  date: string;
  done: ByRoom<string>;
  last: ByRoom<string>;
  codes: ByRoom<string>;
  camera: boolean;
};

export function nextRound(journal: Journal, date = day()): Journal {
  return {
    ...journal,
    date,
    done: {},
    last: { ...journal.last, ...journal.done },
  };
}

export function roomFor(codes: Journal["codes"], barcode: string) {
  return (
    meters.get(barcode) ?? radiators.find((room) => codes[room] === barcode)
  );
}

export function canPair(
  codes: Journal["codes"],
  barcode: string,
  room: Radiator,
) {
  return (
    !codes[room] &&
    !roomFor(codes, barcode) &&
    ![...meters.values()].includes(room)
  );
}

export const demo = import.meta.env.DEV;
const key = demo ? "companion.demo" : "companion.daily";
export function loadJournal(): Journal {
  const empty: Journal = {
    date: day(),
    done: {},
    last: {},
    codes: {},
    camera: true,
  };
  try {
    const journal = {
      ...empty,
      ...JSON.parse(localStorage.getItem(key) ?? "{}"),
    };
    delete journal.sender; // Remove the previous self-reported identity.
    return journal.date === empty.date ? journal : nextRound(journal);
  } catch {
    return empty;
  }
}

export function persist(journal: Journal) {
  try {
    localStorage.setItem(key, JSON.stringify(journal));
    return true;
  } catch {
    return false;
  }
}

// Keep local journal keys compatible with existing barcode associations.
const names: Record<Radiator, string> = {
  "Wohnzimmer (groß)": "living_room_big",
  "Wohnzimmer (klein)": "living_room_small",
  "Room of Requirements": "room_of_requirements",
  Küche: "kitchen",
  Schlafzimmer: "bedroom",
  Bad: "bathroom",
};

type HeatingStatus = {
  name: string;
  last_value: number | null;
  last_timestamp: string | null;
  year_end_required: boolean;
  year_end_year: number | null;
};
export type PendingYears = ByRoom<number>;

export async function currentUser(): Promise<string> {
  const response = await fetch("/api/observations/user", {
    redirect: "manual",
    cache: "no-store",
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error("Anmeldung nicht bestätigt.");
  const user = await response.json();
  if (typeof user?.name !== "string" || !user.name.trim())
    throw new Error("Name fehlt.");
  return user.name;
}

export async function heatingStatus() {
  const response = await fetch("/api/observations/heating", {
    redirect: "manual",
    cache: "no-store",
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok)
    throw new Error(
      "Zählerstände nicht verfügbar. Bitte Verbindung und Anmeldung prüfen.",
    );
  const rows: HeatingStatus[] = await response.json();
  const pending: PendingYears = {};
  const last: Journal["last"] = {};
  const year = Number(day().slice(0, 4));
  for (const room of radiators) {
    const row = rows.find((r) => r.name === names[room]);
    if (!row || typeof row.year_end_required !== "boolean")
      throw new Error(`Zählerstatus fehlt: ${room}`);
    if (row.year_end_required) {
      if (row.year_end_year === null)
        throw new Error(`Abschlussjahr fehlt: ${room}`);
      pending[room] = row.year_end_year;
    } else if (
      row.last_value !== null &&
      row.last_timestamp &&
      day(new Date(row.last_timestamp)).startsWith(`${year}-`)
    ) {
      last[room] = String(row.last_value).replace(".", ",");
    }
  }
  return { pending, last };
}

export async function submitReading(
  room: Radiator,
  value: string,
  yearEnd: boolean,
) {
  const response = await fetch("/api/observations", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      type: "heating",
      name: names[room],
      value: Number(value),
      context: { year_end: yearEnd },
    }),
    redirect: "manual",
    signal: AbortSignal.timeout(15000),
  });
  if (response.status === 204) return;
  if (response.status === 400)
    throw new Error(
      "Wert abgelehnt. Letzten Stand prüfen oder Runde neu öffnen.",
    );
  if ([0, 401, 403].includes(response.status))
    throw new Error("Zugriff verweigert. Bitte neu anmelden.");
  throw new Error(
    "Speicherung nicht bestätigt. Bitte vor erneutem Senden prüfen.",
  );
}

export function failure(e: unknown) {
  return e instanceof Error && e.constructor === Error
    ? e.message
    : "Keine Bestätigung. Bitte Verbindung und gespeicherte Werte prüfen.";
}
