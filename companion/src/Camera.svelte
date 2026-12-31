<script lang="ts">
  import Icon from "./Icon.svelte";
  import {
    consensus,
    createDetector,
    identify,
    type Observation,
  } from "./scanner";

  let {
    paused = $bindable(),
    onscan,
  }: {
    paused: boolean;
    onscan: (barcode?: string, value?: number) => void;
  } = $props();
  let video: HTMLVideoElement = $state()!;
  let lcd: HTMLCanvasElement = $state()!;

  let ready = $state(false);
  let error = $state("");
  let zoom = $state(1);
  // Guide coordinates are in the same 640 × 960 crop as the detector.
  // At this distance the LCD is centred on the manual loupe (320, 336).
  const target = { x: 320, y: 618, width: 128 };
  let label = $state.raw<Observation["label"]>();
  let guide = $derived(label ?? target);

  $effect(() => {
    let disposed = false;
    let stream: MediaStream | undefined;
    let timer: number;
    function stop() {
      disposed = true;
      window.clearTimeout(timer);
      stream?.getTracks().forEach((t) => t.stop());
    }
    async function start() {
      try {
        stream = await navigator.mediaDevices.getUserMedia({
          video: {
            facingMode: { ideal: "environment" },
            width: { ideal: 1920 },
            height: { ideal: 1080 },
          },
          audio: false,
        });
        if (disposed) {
          stop();
          return;
        }
        video.srcObject = stream;
        await video.play();
        if (disposed) return;
        // Request the rear light without making it a condition for scanning.
        const track = stream.getVideoTracks()[0];
        void track
          .applyConstraints?.({
            advanced: [{ torch: true } as MediaTrackConstraintSet],
          })
          .catch(() => {});
        ready = true;
        const output = lcd.getContext("2d")!;
        // Decode into a scratch canvas. An in-flight frame must not change a still.
        const crop = document.createElement("canvas");
        crop.width = lcd.width;
        crop.height = lcd.height;
        const detect = createDetector(crop.getContext("2d")!);
        const recognize = identify();
        const confirm = consensus();
        let lastFrame = -1,
          lastSeen = 0;
        let current: string | undefined;
        let decoding = true;
        async function tick() {
          if (disposed) return;
          if (
            !paused &&
            video.readyState >= 2 &&
            video.currentTime !== lastFrame
          ) {
            lastFrame = video.currentTime;
            const now = performance.now();

            const w = video.videoWidth,
              h = video.videoHeight;
            const scale = Math.min(1, w / 640, h / 960);
            zoom = Math.min(w / 640, h / 960) / scale;
            let frame;
            if (decoding) {
              try {
                frame = await detect(video, now);
              } catch {
                decoding = false;
                error = "Nur Lupe · Zähler selbst wählen";
              }
            }
            if (disposed) return;
            if (!paused) {
              if (frame) {
                output.drawImage(crop, 0, 0);
              } else {
                // The loupe also works without a barcode. Match the mark in the finder.
                output.drawImage(
                  video,
                  w / 2 - 128 * scale,
                  h / 2 - 208 * scale,
                  256 * scale,
                  128 * scale,
                  0,
                  0,
                  lcd.width,
                  lcd.height,
                );
              }
              const code = recognize(frame, now);
              if (code) {
                current = code;
                lastSeen = now;
              } else if (
                now - lastSeen > 1500 ||
                (frame && !frame.tracked && frame.barcode !== current)
              ) {
                current = undefined;
              }
              label =
                current && frame?.barcode === current ? frame.label : undefined;
              const result = confirm(frame, now);
              onscan(
                current,
                result?.barcode === current ? result?.value : undefined,
              );
            }
          }
          timer = window.setTimeout(tick, 115);
        }
        void tick();
      } catch {
        stop();
        error = "Kein Kamerazugriff. Du kannst direkt tippen.";
      }
    }
    void start();
    return stop;
  });
</script>

<div class="camera">
  {#if error && !ready}
    <p class="hint">{error}</p>
  {:else}
    <div class={{ view: true, paused }}>
      <div class="finder">
        <video
          bind:this={video}
          muted
          playsinline
          aria-label="Zähler"
          style:transform="scale({zoom})"
        ></video>
        <svg
          class={{ locked: !!label }}
          viewBox="0 0 640 960"
          fill="none"
          stroke="currentColor"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <g
            transform="translate({guide.x} {guide.y}) scale({guide.width /
              target.width})"
          >
            <!-- The housing extends about 3.5 barcode widths above the label. -->
            <path
              stroke-width="10"
              d="M-48 -452h-28q-24 0-24 24v45 M48 -452h28q24 0 24 24v45 M-100 35v45q0 24 24 24h28 M100 35v45q0 24-24 24H48"
            />
            {#if !label}
              <rect
                x="-70"
                y="-314"
                width="140"
                height="64"
                rx="10"
                stroke-width="7"
              />
              <path d="M-115 0h44 M71 0h44" stroke-width="8" />
            {/if}
          </g>
        </svg>
      </div>
      <button
        class="loupe"
        disabled={!ready}
        onclick={() => (paused = !paused)}
      >
        <canvas bind:this={lcd} width="576" height="288"></canvas>
        {#if ready}
          <span>
            <Icon name={paused ? "play" : "pause"} size={16} />{paused
              ? "Live"
              : "Standbild"}
          </span>
        {:else}<span>Kamera startet …</span>{/if}
      </button>
    </div>
    {#if error}<small>{error}</small>{/if}
  {/if}
</div>

<style>
  .view {
    display: flex;
    justify-content: center;
    gap: 6px;
    height: min(25dvh, 48vw, 220px);
    background: #071917;
    border-radius: 20px;
    overflow: hidden;
  }
  .finder {
    aspect-ratio: 2/3;
    position: relative;
    overflow: hidden;
    flex-shrink: 0;
  }
  .finder svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    color: white;
    filter: drop-shadow(0 1px 2px #001512);
  }
  .finder .locked {
    color: var(--lime);
  }
  video,
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .loupe {
    flex: 1;
    min-width: 0;
    background: transparent;
    padding: 0;
    position: relative;
  }
  canvas {
    object-fit: contain;
  }
  .loupe span {
    position: absolute;
    bottom: 5px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 10px;
    border-radius: 20px;
    font-size: 0.8rem;
    background: #071917dd;
  }
  .paused .loupe span {
    background: var(--lime);
    color: var(--ink);
  }
  .paused .finder {
    opacity: 0.35;
  }
  @media (max-height: 620px) {
    .view {
      height: 128px;
    }
  }
</style>
