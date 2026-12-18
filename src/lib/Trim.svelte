<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { play, toast, type Sound } from "./app.svelte";

  let { sound }: { sound: Sound } = $props();

  let duration = $state(0);
  let peaks = $state<number[]>([]);

  $effect(() => {
    const file = sound.file;
    invoke<{ duration: number; peaks: number[] }>("sound_wave", { file, bins: 120 })
      .then((w) => {
        duration = w.duration;
        const max = Math.max(...w.peaks, 0.0001);
        peaks = w.peaks.map((p) => p / max);
      })
      .catch((e) => toast(String(e)));
  });

  // 0 in the config means "whole clip"; the sliders show real positions.
  const start = $derived(sound.start || 0);
  const end = $derived(sound.end || duration);
  const trimmed = $derived(start > 0 || (sound.end ?? 0) > 0);

  function setStart(v: number) {
    sound.start = Math.min(v, end - 0.1);
    if (sound.start <= 0) sound.start = 0;
  }
  function setEnd(v: number) {
    const e = Math.max(v, start + 0.1);
    sound.end = e >= duration - 0.01 ? 0 : e;
  }
  function reset() {
    sound.start = 0;
    sound.end = 0;
  }

  const fmt = (t: number) => `${t.toFixed(1).replace(".", ",")} s`;
</script>

<div class="trim">
  <div class="head">
    <span>Ausschnitt</span>
    <span class="muted">{fmt(start)} bis {fmt(end)} von {fmt(duration)}</span>
  </div>

  <div class="wave" aria-hidden="true">
    {#each peaks as p, i (i)}
      {@const t = ((i + 0.5) / peaks.length) * duration}
      <span class:out={t < start || t > end} style:height="{Math.max(4, p * 100)}%"></span>
    {/each}
  </div>

  {#if duration > 0}
    <label>
      <span class="muted">Start</span>
      <input type="range" min="0" max={duration} step="0.05" value={start} oninput={(e) => setStart(+e.currentTarget.value)} />
    </label>
    <label>
      <span class="muted">Ende</span>
      <input type="range" min="0" max={duration} step="0.05" value={end} oninput={(e) => setEnd(+e.currentTarget.value)} />
    </label>
  {/if}

  <div class="row">
    <button class="btn" type="button" onclick={() => play(sound)}>Ausschnitt anhören</button>
    <button class="btn" type="button" disabled={!trimmed} onclick={reset}>Ganzen Clip verwenden</button>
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
    display: flex;
    align-items: center;
    gap: 1px;
    height: 56px;
    padding: 4px;
    border-radius: 10px;
    background: var(--control);
  }
  .wave span {
    flex: 1;
    border-radius: 2px;
    background: var(--fill);
  }
  .wave .out {
    background: var(--track);
  }
  label {
    display: grid;
    grid-template-columns: 3rem 1fr;
    align-items: center;
    gap: 0.5rem;
  }
  .note {
    margin: 0;
    font-size: 0.75rem;
  }
</style>
