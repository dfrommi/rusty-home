<script lang="ts">
  import Icon from "./Icon.svelte";
  import Keypad from "./Keypad.svelte";
  import {
    groups,
    report,
    temperature,
    type Plan,
    type Sample,
  } from "./inspections";
  import { demo, failure } from "./readings";
  let {
    inspecting = $bindable(),
    sender = $bindable(),
    onsaved,
    submitReport,
  }: {
    inspecting: boolean;
    sender: string;
    submitReport: (sender: string, text: string) => Promise<void>;
    onsaved: (summary: string) => void;
  } = $props();
  let room = $state("");
  let plan = $state<Plan>();
  let index = $state(0);
  let text = $state("");
  let samples = $state<(Sample | undefined)[]>([]);
  let context = $state<string[]>([]);
  let saving = $state(false);
  let error = $state("");
  let editing = $state(false);
  const ventilation = [
    "Lüftung",
    "Nicht gelüftet",
    "Kürzlich gelüftet",
    "Fenster offen",
  ];
  let conditions = $derived(
    room === "Schlafzimmer"
      ? [
          [
            "Zeitpunkt",
            "Vor dem Lauf",
            "Kurz vor Stopp",
            "15 min danach",
            "45 min danach",
            "Vergleich ohne Lauf",
          ],
          ["Entfeuchter", "Aus", "Mittel", "Hoch"],
          ventilation,
        ]
      : [
          ["Sonnenschutz", "Offen", "Teilweise zu", "Geschlossen"],
          ventilation,
          ["Heizkörper", "Wird wärmer", "Wird kälter", "Unverändert"],
          ...(room === "Wohnzimmer"
            ? [["Sofaplatz", "Am Fenster", "An der Innenwand"]]
            : []),
        ],
  );
  function open(label: string, route: Plan) {
    room = label;
    plan = route;
    samples = [];
    context = [];
    error = "";
    editing = false;
    inspecting = true;
    go(0);
  }
  function go(i: number) {
    index = i;
    text = samples[i]?.value ?? "";
    window.scrollTo(0, 0);
  }
  function advance(review = false) {
    if (!plan || (text && !temperature(text))) return;
    // A correction in the overview is not a new measurement.
    samples[index] = text
      ? { value: text, time: samples[index]?.time ?? new Date() }
      : undefined;
    go(editing || review ? plan.points.length : index + 1);
  }
  function leave() {
    if ((samples.some(Boolean) || text) && !confirm("Messung verwerfen?"))
      return;
    inspecting = false;
  }
  async function save() {
    if (!plan || saving || !samples.some(Boolean)) return;
    saving = true;
    error = "";
    try {
      if (!demo)
        await submitReport(sender, report(room, plan, samples, context));
      onsaved(`${room} · ${plan.title} ${demo ? "getestet" : "gesendet"}`);
      inspecting = false;
      window.scrollTo(0, 0);
    } catch (e) {
      error = failure(e);
    } finally {
      saving = false;
    }
  }
</script>

{#if !inspecting || !plan}
  <h1>Oberflächen</h1>
  {#each groups as group}
    <h2>{group.room}</h2>
    <section class="list">
      {#each group.plans as route}
        <button class="row" onclick={() => open(group.room, route)}>
          <span class="mark"><Icon name={group.icon} /></span>{route.title}
          <span class="end">
            {route.points.length} Messpunkte <Icon name="next" size={17} />
          </span>
        </button>
      {/each}
    </section>
  {/each}
{:else if index < plan.points.length}
  <div class="entry">
    <div class="toolbar">
      <button
        class="back"
        onclick={() =>
          editing ? go(plan!.points.length) : index ? go(index - 1) : leave()}
      >
        <Icon name="back" />Zurück
      </button>
      <small>{index + 1} / {plan.points.length}{demo ? " · Demo" : ""}</small>
      <button
        disabled={!!text && !temperature(text)}
        onclick={() => advance(true)}
      >
        Übersicht
      </button>
    </div>
    <div>
      <small>{room} · {plan.title}</small>
      <h1>{plan.points[index]}</h1>
      <p class="hint">
        {plan.hint ??
          "Auf Glas und Metall eine matte Messfläche verwenden. Erst die Temperatur angleichen lassen."}
      </p>
    </div>
    <div class="value-line">
      <div>
        <small>IR-Thermometer</small>
        <output class={{ empty: !text }}>{text || "–"} °C</output>
      </div>
      <button
        class="chip"
        onclick={() =>
          (text = text.startsWith("-") ? text.slice(1) : "-" + text)}
      >
        ±
      </button>
      {#if text}<button class="chip" onclick={() => (text = "")}>
          Löschen
        </button>{/if}
    </div>
    <Keypad bind:text temperature disabled={false} />
    {#if text && !temperature(text) && text !== "-" && !text.endsWith(",")}<small>
        Bitte Temperatur mit Komma eingeben, z. B. 16,4.
      </small>{/if}
    <button
      class={{ primary: true, skip: !text }}
      disabled={!!text && !temperature(text)}
      onclick={() => advance()}
    >
      {text
        ? editing || index === plan.points.length - 1
          ? "Zur Übersicht"
          : "Weiter"
        : samples[index]
          ? "Wert entfernen"
          : "Überspringen"}
      <Icon name="arrow" />
    </button>
  </div>
{:else}
  <div class="toolbar">
    <button class="back" disabled={saving} onclick={leave}>
      <Icon name="back" />Abbrechen
    </button>
    <small>{room}</small>
  </div>
  <h1>{plan.title}</h1>
  <section class="list review">
    {#each plan.points as point, i}
      <button
        class="row"
        disabled={saving}
        onclick={() => {
          editing = true;
          go(i);
        }}
      >
        {point}<span class="end">
          {samples[i] ? `${samples[i]?.value} °C` : "Ergänzen"}
          <Icon name="next" size={16} />
        </span>
      </button>
    {/each}
  </section>
  <h2>Umstände · optional</h2>
  <div class="conditions">
    {#each conditions as options, i}
      <label>
        {options[0]}
        <select bind:value={context[i]} disabled={saving}>
          <option value="">Keine Angabe</option>
          {#each options.slice(1) as option}<option
              value="{options[0]}: {option}"
            >
              {option}
            </option>{/each}
        </select>
      </label>
    {/each}
    <label>
      Name
      <input placeholder="Companion" bind:value={sender} disabled={saving} />
    </label>
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
  <button
    class="primary"
    disabled={saving || !samples.some(Boolean)}
    onclick={save}
  >
    {saving ? "Sende …" : demo ? "Bericht testen" : "Als Feedback senden"}
    <Icon name="check" />
  </button>
{/if}

<style>
  h1 {
    margin: 8px 0 16px;
  }
  .toolbar button:last-child {
    color: var(--lime);
  }
  .review .end {
    color: var(--lime);
  }
  .conditions {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
    margin-bottom: 20px;
  }
  label {
    font-size: 0.84rem;
    color: var(--muted);
    min-width: 0;
  }
  select,
  input {
    display: block;
    width: 100%;
    margin-top: 5px;
    font-size: 1rem;
    color: var(--text);
  }
  .skip {
    background: var(--card);
    color: var(--muted);
  }
  .toolbar button:disabled {
    opacity: 0.5;
  }
  .chip {
    padding: 0 16px;
  }
</style>
