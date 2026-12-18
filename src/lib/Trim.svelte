<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import { play, stopAll, toast, type Sound } from "./app.svelte";

  let { sound }: { sound: Sound } = $props();

  let duration = $state(0);
  let peaks = $state<number[]>([]);
  let wave: HTMLDivElement;

  $effect(() => {
    const file = sound.file;
    invoke<{ duration: number; peaks: number[] }>("sound_wave", { file, bins: 160 })
      .then((w) => {
        duration = w.duration;
        const max = Math.max(...w.peaks, 0.0001);
        peaks = w.peaks.map((p) => p / max);
      })
      .catch((e) => toast(String(e)));
  });

  // 0 in the config means "whole clip"; the editor works with real positions.
  const start = $derived(sound.start || 0);
  const end = $derived(sound.end || duration);
  const trimmed = $derived(start > 0 || (sound.end ?? 0) > 0);
  const MIN = 0.1;

  function set(s: number, e: number) {
    s = Math.max(0, Math.min(s, duration));
    e = Math.max(0, Math.min(e, duration));
    if (e - s < MIN) return;
    sound.start = s < 0.01 ? 0 : s;
    sound.end = e > duration - 0.01 ? 0 : e;
  }

  // ---------- dragging ----------
  // Grab a handle to move it, drag inside the selection to shift it, drag anywhere else for a new range.
  let drag = $state<{ mode: "start" | "end" | "move" | "new"; anchor: number; s: number; e: number } | null>(null);
  const pct = (t: number) => (duration ? (t / duration) * 100 : 0);
  const timeAt = (x: number) => {
    const r = wave.getBoundingClientRect();
    return Math.max(0, Math.min(1, (x - r.left) / r.width)) * duration;
  };

  function down(ev: PointerEvent) {
    if (!duration) return;
    wave.setPointerCapture(ev.pointerId);
    const t = timeAt(ev.clientX);
    const px = (duration / wave.clientWidth) * 8; // 8 px grab zone around a handle
    const mode = Math.abs(t - start) < px ? "start" : Math.abs(t - end) < px ? "end" : t > start && t < end ? "move" : "new";
    drag = { mode, anchor: t, s: start, e: end };
    if (mode === "new") set(t, t + MIN);
  }

  function move(ev: PointerEvent) {
    if (!drag) return;
    const t = timeAt(ev.clientX);
    const { mode, anchor, s, e } = drag;
    if (mode === "start") set(Math.min(t, end - MIN), end);
    else if (mode === "end") set(start, Math.max(t, start + MIN));
    else if (mode === "move") {
      const d = Math.max(-s, Math.min(t - anchor, duration - e));
      set(s + d, e + d);
    } else set(Math.min(anchor, t), Math.max(anchor, t));
  }

  function up() {
    drag = null;
  }

  function key(which: "start" | "end", ev: KeyboardEvent) {
    const step = ev.shiftKey ? 1 : 0.1;
    const d = ev.key === "ArrowLeft" || ev.key === "ArrowDown" ? -step : ev.key === "ArrowRight" || ev.key === "ArrowUp" ? step : 0;
    if (!d) return;
    ev.preventDefault();
    if (which === "start") set(start + d, end);
    else set(start, end + d);
  }

  // ---------- playhead ----------
  // Runs on the clock, not on the audio device: close enough to see where you are.
  let head = $state<number | null>(null);
  let raf = 0;

  async function preview() {
    cancelAnimationFrame(raf);
    await play(sound);
    const from = start;
    const to = end;
    const t0 = performance.now();
    const tick = (now: number) => {
      const t = from + (now - t0) / 1000;
      if (t >= to) return (head = null);
      head = t;
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
  }

  function stop() {
    cancelAnimationFrame(raf);
    head = null;
    stopAll();
  }

  onDestroy(() => cancelAnimationFrame(raf));

  const fmt = (t: number) => `${t.toFixed(1).replace(".", ",")} s`;
</script>

<div class="trim">
  <div class="head">
    <span>Ausschnitt</span>
    <span class="muted">{fmt(start)} bis {fmt(end)} von {fmt(duration)}</span>
  </div>

  <div
    class="wave"
    class:dragging={!!drag}
    bind:this={wave}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    role="group"
    aria-label="Wellenform: ziehen wählt den Ausschnitt"
  >
    <div class="bars" aria-hidden="true">
      {#each peaks as p, i (i)}
        {@const t = ((i + 0.5) / peaks.length) * duration}
        <span class:out={t < start || t > end} style:height="{Math.max(4, p * 100)}%"></span>
      {/each}
    </div>
    {#if duration}
      <div class="sel" style:left="{pct(start)}%" style:width="{pct(end - start)}%" aria-hidden="true"></div>
      <div
        class="handle"
        style:left="{pct(start)}%"
        role="slider"
        tabindex="0"
        aria-label="Start"
        aria-valuemin={0}
        aria-valuemax={duration}
        aria-valuenow={start}
        aria-valuetext={fmt(start)}
        onkeydown={(e) => key("start", e)}
      ></div>
      <div
        class="handle"
        style:left="{pct(end)}%"
        role="slider"
        tabindex="0"
        aria-label="Ende"
        aria-valuemin={0}
        aria-valuemax={duration}
        aria-valuenow={end}
        aria-valuetext={fmt(end)}
        onkeydown={(e) => key("end", e)}
      ></div>
      {#if head !== null}
        <div class="playhead" style:left="{pct(head)}%" aria-hidden="true"></div>
      {/if}
    {/if}
  </div>
  <p class="muted note">In der Wellenform ziehen wählt den Ausschnitt. Ränder ziehen passt ihn an, in der Mitte ziehen verschiebt ihn.</p>

  <div class="row">
    {#if head === null}
      <button class="btn" type="button" onclick={preview}>Ausschnitt anhören</button>
    {:else}
      <button class="btn" type="button" onclick={stop}>Stopp</button>
    {/if}
    <button class="btn" type="button" disabled={!trimmed} onclick={() => ((sound.start = 0), (sound.end = 0))}>Ganzen Clip verwenden</button>
  </div>
  <p class="muted note">Die Datei wird nicht verändert. Du kannst jederzeit zurück zum ganzen Clip.</p>
</div>

<style>
  .trim {
    display: grid;
    gap: 0.5rem;
    font-size: 0.8125rem;
  }
  .head {
    display: flex;
    justify-content: space-between;
    font-variant-numeric: tabular-nums;
  }
  .wave {
    position: relative;
    height: 72px;
    border-radius: 10px;
    background: var(--control);
    cursor: crosshair;
    touch-action: none;
    user-select: none;
  }
  .wave.dragging {
    cursor: grabbing;
  }
  .bars {
    position: absolute;
    inset: 6px 0;
    display: flex;
    align-items: center;
    gap: 1px;
    pointer-events: none;
  }
  .bars span {
    flex: 1;
    border-radius: 2px;
    background: var(--fill);
  }
  .bars .out {
    background: var(--track);
  }
  .sel {
    position: absolute;
    top: 0;
    bottom: 0;
    background: color-mix(in srgb, var(--fill) 14%, transparent);
    pointer-events: none;
  }
  .handle {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 3px;
    margin-left: -1.5px;
    border-radius: 2px;
    background: var(--label);
    cursor: ew-resize;
  }
  .handle::after {
    content: "";
    position: absolute;
    top: 50%;
    left: 50%;
    width: 10px;
    height: 22px;
    translate: -50% -50%;
    border-radius: 4px;
    background: var(--label);
  }
  .handle:focus-visible {
    outline: 2px solid var(--fill);
    outline-offset: 2px;
  }
  .playhead {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    margin-left: -1px;
    background: #ff453a;
    pointer-events: none;
  }
  .note {
    margin: 0;
    font-size: 0.75rem;
  }
</style>
