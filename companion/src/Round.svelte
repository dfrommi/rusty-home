<script lang="ts">
  import { untrack } from "svelte";
  import Camera from "./Camera.svelte";
  import Icon from "./Icon.svelte";
  import Keypad from "./Keypad.svelte";
  import {
    canPair,
    day,
    demo,
    failure,
    heatingStatus,
    nextRound,
    parseReading,
    radiators,
    roomFor,
    submitReading,
    type Journal,
    type PendingYears,
    type Radiator,
  } from "./readings";

  let {
    journal = $bindable(),
    start,
    pending,
    close,
  }: {
    journal: Journal;
    pending: PendingYears;
    start?: Radiator;
    close: () => void;
  } = $props();
  let available = $derived(radiators.filter((r) => !journal.done[r]));
  let room = $state(untrack(() => start ?? available[0]));
  let manual = $state(untrack(() => !!start));
  let text = $state("");
  let value = $derived(parseReading(text));
  let saving = $state(false);
  let error = $state("");
  let saved = $state("");
  let visible = $state(true);
  let paused = $state(false);
  let code = $state("");
  let detected = $derived(roomFor(journal.codes, code));
  let suggestion = $state<number>();
  let conflict = $derived(!!detected && detected !== room);
  let unknown = $derived(!!code && !detected && !manual);
  let alreadyRead = $derived(detected && journal.done[detected]);
  let moving = $derived(alreadyRead && !manual && !text);
  let closed = $state<PendingYears>({});
  let yearEnd = $derived(closed[room] ? undefined : pending[room]);
  let missingHistory = $derived(
    yearEnd !== undefined && yearEnd !== Number(day().slice(0, 4)) - 1,
  );
  let stale = $state(false);
  let blocked = $derived(
    stale || saving || conflict || unknown || missingHistory,
  );
  let last = $derived(journal.last[room]);

  function scan(barcode = "", reading?: number) {
    if (saving || stale) return;
    if (barcode !== code) suggestion = undefined;
    code = barcode;
    if (!barcode) return;
    if (!manual && !text && detected && !journal.done[detected])
      room = detected;
    if (reading !== undefined) suggestion = reading;
  }
  function pick(label: Radiator) {
    if (label !== room) text = "";
    room = label;
    manual = true;
    error = "";
    saved = "";
  }
  function cameraToggle() {
    journal.camera = !journal.camera;
    paused = false;
    scan();
  }
  async function save() {
    if (blocked || !value || journal.done[room]) return;
    saving = true;
    error = "";
    const reading = value;
    try {
      const date = day();
      if (!demo) await submitReading(room, reading, yearEnd !== undefined);
      if (yearEnd !== undefined) {
        saved = `Jahresabschluss ${yearEnd} gespeichert`;
        closed[room] = yearEnd;
        manual = true;
        text = "";
        paused = false;
        suggestion = undefined;
        return;
      }
      if (journal.date !== date) journal = nextRound(journal, date);
      journal.done[room] = reading.replace(".", ",");
      saved = `${room} · ${journal.done[room]}`;
      if (!available.length) {
        close();
        return;
      }
      room = available[0];
      manual = false;
      text = "";
      paused = false;
      suggestion = undefined;
    } catch (e) {
      stale = true;
      error = failure(e);
      try {
        const status = await heatingStatus();
        if (status.pending[room] !== yearEnd) {
          error =
            "Zählerstatus geändert. Runde neu öffnen und Anzeige erneut ablesen.";
        } else {
          journal.last = status.last;
          stale = false;
        }
      } catch {
        error += " Status nicht verfügbar. Runde neu öffnen.";
      }
    } finally {
      saving = false;
    }
  }
</script>

<svelte:document
  onvisibilitychange={() => {
    visible = !document.hidden;
    if (!visible) {
      paused = false;
      scan();
    }
  }}
/>
<div class="entry">
  <div class="toolbar">
    <button class="back" disabled={saving} onclick={close}>
      <Icon name="back" />Runde
    </button>
    <small>
      {radiators.length - available.length} / {radiators.length}{demo
        ? " · Demo"
        : ""}
    </small>
    <button
      class="toggle"
      aria-label="Kamera"
      aria-pressed={journal.camera}
      disabled={saving}
      onclick={cameraToggle}
    >
      <Icon name="camera" size={19} />{journal.camera ? "Ein" : "Aus"}
    </button>
  </div>
  <div>
    <div class="room">
      <h1>
        {moving ? "Nächster Heizkörper" : unknown ? "Heizkörper wählen" : room}
      </h1>
      <Icon name="down" />
      <select
        aria-label="Heizkörper wählen"
        disabled={saving || stale}
        value={unknown || moving ? "" : room}
        onchange={(e) => {
          const choice = e.currentTarget.value;
          if (choice === "forget") {
            delete journal.codes[room];
            pick(room);
          } else pick(choice as Radiator);
        }}
      >
        <option value="" disabled>Heizkörper wählen</option>
        {#each available as label}<option value={label}>{label}</option>{/each}
        {#if !moving && !unknown && journal.codes[room]}
          <option value="forget">
            Zuordnung lösen · {journal.codes[room]?.slice(1, -1)}
          </option>
        {/if}
      </select>
    </div>
    <div class="status" aria-live="polite">
      {#if conflict && detected}
        {#if alreadyRead}<Icon name="check" size={17} />{detected} · {alreadyRead}
          erfasst
        {:else}<button onclick={() => pick(detected!)}>
            {detected} erkannt · Wechseln <Icon name="arrow" size={16} />
          </button>{/if}
      {:else if code && manual && canPair(journal.codes, code, room)}
        <button disabled={saving} onclick={() => (journal.codes[room] = code)}>
          Nr. {code.slice(1, -1)} hier merken <Icon name="check" size={17} />
        </button>
      {:else if code}<Icon name="scan" size={16} />Nr. {code.slice(1, -1)} · {detected
          ? "Erkannt"
          : "Unbekannt"}
      {:else if saved && !text}<Icon name="check" size={17} />{saved}
      {:else if journal.camera}{manual
          ? "Manuell gewählt"
          : "Zähler in den Rahmen halten"}
      {:else}Ohne Kamera{/if}
    </div>
  </div>
  {#if journal.camera && visible}
    <Camera bind:paused onscan={scan} />
  {/if}
  <div class="value-line">
    <div>
      <small>
        {moving
          ? "Nächsten Zähler zeigen"
          : missingHistory
            ? `Abschluss ${yearEnd} fehlt · Historie prüfen`
            : yearEnd
              ? `Jahresabschluss ${yearEnd} · Wert mit M`
              : text && last
                ? `Zuletzt: ${last}`
                : "Zählerstand (nach FC)"}
      </small>
      <output class={{ empty: !text }}>{text || "–"}</output>
    </div>
    {#if text}<button
        class="chip"
        disabled={saving || stale}
        onclick={() => {
          text = "";
          error = "";
        }}
      >
        Löschen
      </button>
    {:else if !yearEnd && !closed[room] && suggestion !== undefined && detected === room && !blocked}
      <button class="chip" onclick={() => (text = String(suggestion))}>
        Vorschlag: {suggestion}
        <Icon name="check" size={16} />
      </button>
    {:else if last && !blocked}
      <button class="chip" onclick={() => (text = last!)}>
        Letzter Wert: {last}
      </button>
    {/if}
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
  <Keypad bind:text disabled={blocked} />
  <button class="primary" disabled={blocked || !value} onclick={save}>
    {saving
      ? "Speichere …"
      : yearEnd
        ? "Jahresabschluss speichern"
        : available.length === 1
          ? "Runde abschließen"
          : "Speichern & weiter"}
    <Icon name={available.length === 1 ? "check" : "arrow"} />
  </button>
</div>

<style>
  .room {
    display: flex;
    align-items: center;
    gap: 8px;
    position: relative;
    min-height: 44px;
  }
  .room :global(svg) {
    color: var(--lime);
  }
  .room select {
    position: absolute;
    inset: 0;
    opacity: 0;
    width: 100%;
    height: 100%;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 24px;
    color: var(--muted);
    font-size: 0.87rem;
  }
  .status button {
    font-size: inherit;
    color: var(--lime);
    padding: 0;
    min-height: 44px;
    margin: -8px 0;
  }
  .toggle {
    font-size: 0.87rem;
    color: var(--muted);
    padding: 0 6px;
  }
  .toggle[aria-pressed="true"] {
    color: var(--lime);
  }
  @media (max-height: 620px) {
    .room {
      min-height: 36px;
    }
    .status {
      font-size: 0.79rem;
      min-height: 20px;
    }
  }
</style>
