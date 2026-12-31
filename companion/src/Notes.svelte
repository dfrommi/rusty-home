<script lang="ts">
  import { demo, failure } from "./readings";
  import Icon from "./Icon.svelte";
  let {
    sender = $bindable(),
    submitReport,
  }: {
    sender: string;
    submitReport: (sender: string, text: string) => Promise<void>;
  } = $props();
  const topics = [
    {
      name: "Wärmegefühl",
      fields: [
        [
          "Sitzplatz",
          "Schreibtisch",
          "Sofa am Fenster",
          "Sofa an der Innenwand",
        ],
        ["Empfinden", "Kalt", "Angenehm", "Warm"],
      ],
      hint: "Wo ist es kalt? Tätigkeit, Kleidung, Vergleich zu gestern …",
    },
    {
      name: "Arbeitszimmer",
      fields: [
        [
          "Beobachtung",
          "Arbeit beendet",
          "Monitor im Standby",
          "Pause begonnen",
          "Zurück am Tisch",
          "Kurzer Besuch",
          "Arbeit ohne Monitor",
        ],
      ],
      hint: "Monitor an? Hat die Heizung passend reagiert?",
    },
    {
      name: "Waschmaschine",
      fields: [
        [
          "Beobachtung",
          "Fertig",
          "Ausgeschaltet",
          "Meldung verschwunden",
          "Meldung noch da",
        ],
      ],
      hint: "Wann kam die Meldung? Was zeigt das iPhone?",
    },
    { name: "Freie Notiz", fields: [], hint: "Was ist dir aufgefallen?" },
  ];
  let topic = $state(topics[0]);
  let choices = $state<string[]>([]);
  let note = $state("");
  let saving = $state(false);
  let error = $state("");
  let saved = $state("");
  let valid = $derived(
    topic.fields.length
      ? topic.fields.every((_, i) => !!choices[i])
      : !!note.trim(),
  );
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!valid || saving) return;
    saving = true;
    error = "";
    saved = "";
    const text = [topic.name, ...choices, note.trim()]
      .filter(Boolean)
      .join(" · ");
    try {
      if (!demo) await submitReport(sender, text);
      saved = `${demo ? "Getestet" : "Gesendet"} · ${new Date().toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" })}`;
      if (topic.fields.length === 2) choices = [choices[0]];
      else choices = [];
      note = "";
    } catch (e) {
      error = failure(e);
    } finally {
      saving = false;
    }
  }
</script>

<form onsubmit={save}>
  <h1>Beobachtung</h1>
  <select
    aria-label="Thema"
    disabled={saving}
    bind:value={topic}
    onchange={() => {
      choices = [];
      saved = "";
      error = "";
    }}
  >
    {#each topics as item}<option value={item}>{item.name}</option>{/each}
  </select>
  {#each topic.fields as field, i}
    <h2>{field[0]}</h2>
    <div class="choices">
      {#each field.slice(1) as option}
        <button
          type="button"
          class="chip"
          disabled={saving}
          aria-pressed={choices[i] === option}
          onclick={() => {
            choices[i] = option;
            saved = "";
          }}
        >
          {option}
        </button>
      {/each}
    </div>
  {/each}
  <textarea
    aria-label="Notiz"
    placeholder={topic.hint}
    rows="3"
    bind:value={note}
    disabled={saving}></textarea>
  <input
    aria-label="Name"
    placeholder="Name (optional)"
    bind:value={sender}
    disabled={saving}
  />
  {#if error}<p role="alert">{error}</p>{/if}
  {#if saved}<p role="status" class="success">
      <Icon name="check" />{saved}
    </p>{/if}
  <button class="primary" disabled={!valid || saving}>
    {saving ? "Sende …" : demo ? "Feedback testen" : "Feedback senden"}
    <Icon name="arrow" />
  </button>
</form>

<style>
  select,
  textarea,
  input {
    display: block;
    width: 100%;
    margin-top: 16px;
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }
  .chip {
    flex: auto;
    font-weight: 510;
    color: var(--text);
    background: var(--card);
  }
  .chip[aria-pressed="true"] {
    background: var(--lime);
    color: var(--ink);
  }
  .primary {
    margin-top: 16px;
  }
</style>
