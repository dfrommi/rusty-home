<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import Round from "./Round.svelte";
  import {
    day,
    failure,
    heatingStatus,
    type PendingYears,
    demo,
    loadJournal,
    nextRound,
    persist,
    radiators,
    currentUser,
    type Radiator,
  } from "./readings";

  const icons = ["sofa", "sofa", "desk", "kitchen", "bed", "bath"] as const;

  let journal = $state(loadJournal());
  let stored = $state(true);
  let now = $state(new Date());
  let count = $derived(Object.keys(journal.done).length);
  let complete = $derived(count === radiators.length);
  let reading = $state(false);
  let start = $state<Radiator>();
  let pending = $state<PendingYears>({});
  let loading = $state(false);
  let error = $state("");
  let name = $state("");
  let identified = $derived(demo || !!name);
  async function identify() {
    if (demo || loading) return;
    loading = true;
    error = "";
    name = "";
    try {
      name = await currentUser();
    } catch {
      error = "Anmeldung nicht bestätigt. Bitte Verbindung und Zugriff prüfen.";
    } finally {
      loading = false;
    }
  }
  onMount(() => {
    void identify();
  });
  $effect(() => {
    stored = persist(journal);
  });

  function refresh() {
    now = new Date();
    if (!reading && journal.date !== day(now)) journal = nextRound(journal);
  }
  async function openRound(room?: Radiator) {
    refresh();
    if (complete) {
      if (!confirm("Alle Werte sind gespeichert. Eine weitere Runde beginnen?"))
        return;
    }
    error = "";
    if (!demo) {
      loading = true;
      try {
        const status = await heatingStatus();
        pending = status.pending;
        if (complete) journal = nextRound(journal);
        journal.last = status.last;
      } catch (e) {
        error = failure(e);
        return;
      } finally {
        loading = false;
      }
    } else if (complete) journal = nextRound(journal);
    start = room;
    reading = true;
    window.scrollTo(0, 0);
  }
</script>

<svelte:document
  onvisibilitychange={() => {
    if (!document.hidden) {
      refresh();
      if (!reading) void identify();
    }
  }}
/>
<main>
  {#if reading}
    <Round
      bind:journal
      {start}
      {pending}
      close={() => {
        reading = false;
        refresh();
      }}
    />
  {:else}
    <header>
      <img src="/icon.png" width="40" height="40" alt="" />Rusty Home
      {#if demo}<span class="demo">Demo</span>{/if}
      <small>
        {#if name}<strong>{name}</strong>{/if}
        {now.toLocaleDateString("de-DE", {
          weekday: "short",
          day: "numeric",
          month: "short",
          timeZone: "Europe/Berlin",
        })}
      </small>
    </header>
    {#if !identified && !loading}<button onclick={identify}>
        Erneut versuchen
      </button>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
    <section class="hero">
      <div class="title">
        <div>
          <small>{complete ? "Alles abgelesen" : "Heutige Runde"}</small>
          <h1>Heizkörper</h1>
        </div>
        <strong>{count} <span>/ {radiators.length}</span></strong>
      </div>
      <div class="progress">
        {#each radiators as _, i}<i class={{ done: i < count }}></i>{/each}
      </div>
      <button
        class="primary"
        disabled={loading || !identified}
        onclick={() => openRound()}
      >
        <Icon name={journal.camera ? "scan" : "note"} />
        {complete
          ? "Weitere Runde"
          : count
            ? "Runde fortsetzen"
            : "Runde starten"}
      </button>
    </section>
    <h2>Heizkörper wählen</h2>
    <section class="list">
      {#each radiators as label, i}
        <button
          class="row"
          disabled={loading || !identified || !!journal.done[label]}
          onclick={() => openRound(label)}
        >
          <span class={{ mark: true, done: !!journal.done[label] }}>
            <Icon name={journal.done[label] ? "check" : icons[i]} size={20} />
          </span>
          {label}
          {#if journal.done[label]}<b>{journal.done[label]}</b>{:else}<span
              class="end"
            >
              <Icon name="next" size={18} />
            </span>{/if}
        </button>
      {/each}
    </section>
    {#if !stored}<p role="alert">
        Fortschritt nur bis zum Schließen verfügbar.
      </p>{/if}
    {#if demo}<p class="foot">Demo · Keine Übertragung an Rusty Home</p>{/if}
  {/if}
</main>

<style>
  header {
    display: flex;
    align-items: center;
    font-size: 1.04rem;
    letter-spacing: -0.03em;
    font-weight: 680;
    margin: 0 0 16px -6px;
  }
  header small strong {
    display: block;
    font-size: 1rem;
    letter-spacing: normal;
  }
  header small {
    text-align: right;
    margin-left: auto;
    letter-spacing: 0;
    font-weight: 450;
  }
  .demo {
    font-size: 0.69rem;
    color: var(--lime);
    padding: 3px 7px;
    margin-left: 8px;
    background: var(--tint);
    border-radius: 8px;
    letter-spacing: 0;
  }
  .hero {
    border-radius: 24px;
    padding: 20px;
    background: linear-gradient(115deg, #244c43, #193e37);
    box-shadow: inset 0 1px #ffffff0f;
  }
  .title {
    display: flex;
    justify-content: space-between;
    align-items: end;
  }
  h1 {
    margin-top: 3px;
  }
  strong {
    font-variant-numeric: tabular-nums;
    font-size: 1.55rem;
    color: var(--lime);
    letter-spacing: -0.05em;
  }
  strong span {
    color: var(--muted);
    font-weight: 500;
    font-size: 1.12rem;
  }
  .progress {
    display: flex;
    gap: 5px;
    margin: 17px 0 20px;
  }
  .progress i {
    height: 5px;
    border-radius: 8px;
    background: #496963;
    flex: 1;
  }
  .progress .done {
    background: var(--lime);
  }
  .row b {
    margin-left: auto;
    color: var(--lime);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .mark.done {
    color: var(--lime);
    background: var(--tint);
  }
  .row:disabled {
    color: var(--muted);
  }
  .foot {
    text-align: center;
    font-size: 0.8rem;
    color: var(--muted);
    margin: 18px 0 0;
  }
</style>
