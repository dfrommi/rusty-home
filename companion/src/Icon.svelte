<script lang="ts">
  const paths = {
    scan: "M8 3H5a2 2 0 0 0-2 2v3m13-5h3a2 2 0 0 1 2 2v3M3 16v3a2 2 0 0 0 2 2h3m8 0h3a2 2 0 0 0 2-2v-3M7 8v8m3-8v8m4-8v8m3-8v8",
    note: "M13 4H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-7M17 3l4 4-10 10-5 1 1-5z",
    next: "m9 6 6 6-6 6",
    back: "m15 6-6 6 6 6",
    down: "m6 9 6 6 6-6",
    check: "m4 12 5 5L20 6",
    arrow: "M4 12h16m-7-7 7 7-7 7",
    delete: "M9 5h11a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9l-7-7zM12 9l6 6m0-6-6 6",
    pause: "M7 5v14m10-14v14",
    play: "M6 4v16l13-8Z",
    camera:
      "M8 6l2-3h4l2 3h4a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM16 13a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
    sofa: "M5 10V7q0-3 3-3h8q3 0 3 3v3M6 18v2m12-2v2M6 14h12v-2a2 2 0 1 1 4 0v4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-4a2 2 0 1 1 4 0z",
    desk: "M5 4h14a2 2 0 0 1 2 2v9H3V6a2 2 0 0 1 2-2M2 19h20",
    kitchen: "M5 3v5a3 3 0 0 0 6 0V3M8 3v18m11 0V3q-5 2-4 11h4",
    bed: "M3 19V5m0 11h18v3m0-3v-4a3 3 0 0 0-3-3h-6v7M9 10a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
    bath: "M2 12h20m-18 0v2q0 5 5 5h6q5 0 5-5v-2M6 21l1-2m11 2-1-2M5 12V6q0-5 5-2l1 1M9 7l4-4",
  };
  let { name, size = 21 }: { name: keyof typeof paths; size?: number } =
    $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={paths[name]} />
</svg>
