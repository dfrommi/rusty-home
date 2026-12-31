<script lang="ts">
  import Icon from "./Icon.svelte";
  let {
    text = $bindable(),
    disabled,
    temperature = false,
  }: { text: string; disabled: boolean; temperature?: boolean } = $props();
  function type(key: string) {
    if (disabled) return;
    if (key === "Backspace") text = text.slice(0, -1);
    else if (key === "-" && temperature)
      text = text.startsWith("-") ? text.slice(1) : "-" + text;
    else if (key === "," && !text.includes(","))
      text += /\d$/.test(text) ? "," : "0,";
    else if (/^\d$/.test(key) && text.length < 10) text += key;
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.target instanceof HTMLSelectElement || e.metaKey || e.ctrlKey) return;
    type(e.key === "." ? "," : e.key);
  }}
/>
<div class="pad">
  {#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", ",", "0", "Backspace"] as key}
    <button
      {disabled}
      aria-label={key === "Backspace" ? "Ziffer löschen" : key}
      onclick={() => type(key)}
    >
      {#if key === "Backspace"}<Icon name="delete" size={25} />{:else}{key}{/if}
    </button>
  {/each}
</div>

<style>
  .pad {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: clamp(5px, 0.9dvh, 10px);
  }
  button {
    min-height: clamp(44px, 7dvh, 68px);
    font-size: 1.55rem;
    font-weight: 510;
    background: var(--card);
    border-radius: 16px;
    box-shadow: inset 0 1px #ffffff08;
  }
  button:disabled {
    opacity: 0.45;
  }
  button:nth-last-child(3),
  button:last-child {
    color: var(--muted);
    background: #ffffff08;
  }
</style>
