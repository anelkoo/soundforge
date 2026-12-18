<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { app, isLinux, isVirtual, pills, play, toast, uid } from "./app.svelte";

  let source = $state<"mic" | "desktop">("mic");
  let device = $state("");
  let recording = $state(false);
  let busy = $state(false);
  let seconds = $state(0);
  let timer: ReturnType<typeof setInterval>;
  let last = $state<string[]>([]);

  // Windows records an output device directly (loopback); Linux records its "Monitor of …" source.
  const monitorSrc = (d: string) => /^Monitor of /i.test(d);
  const list = $derived(
    source === "mic"
      ? app.devices.inputs.filter((d) => !monitorSrc(d) && !isVirtual(d))
      : isLinux
        ? app.devices.inputs.filter((d) => monitorSrc(d) && !isVirtual(d))
        : app.devices.outputs.filter((o) => !isVirtual(o)),
  );

  $effect(() => {
    // Sensible default: your mic, or the headphones you listen on.
    if (!list.includes(device)) {
      const want = source === "mic" ? app.cfg.input : isLinux ? `Monitor of ${app.cfg.monitor}` : app.cfg.monitor;
      device = list.includes(want) ? want : list[0] || "";
    }
  });
  $effect(() => {
    source;
    pills();
  });

  async function toggle() {
    busy = true;
    try {
      if (!recording) {
        await invoke("start_recording", { device, loopback: source === "desktop" && !isLinux });
        recording = true;
        seconds = 0;
        timer = setInterval(() => seconds++, 1000);
      } else {
        clearInterval(timer);
        recording = false;
        const s = await invoke<{ file: string; name: string }>("stop_recording");
        const n = app.cfg.sounds.filter((x) => x.category === "Aufnahmen").length + 1;
        const sound = { id: uid(), file: s.file, name: `${s.name} ${n}`, category: "Aufnahmen", volume: 1, hotkey: "", favorite: false };
        if (!app.cfg.categories.includes("Aufnahmen")) app.cfg.categories.push("Aufnahmen");
        app.cfg.sounds.push(sound);
        last = [sound.id, ...last].slice(0, 5);
        toast(`„${sound.name}“ liegt jetzt im Soundboard`);
      }
    } catch (e) {
      clearInterval(timer);
      recording = false;
      toast(String(e));
    }
    busy = false;
  }

  const clock = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  const recent = $derived(last.map((id) => app.cfg.sounds.find((s) => s.id === id)).filter((s) => !!s));
</script>

<div class="toolbar">
  <div>
    <h1>Recorder</h1>
    <p class="muted">Aufnahmen landen im Soundboard unter „Aufnahmen“.</p>
  </div>
</div>

<section class="card">
  <div class="card-head">
    <div class="tabs" role="tablist" aria-label="Quelle">
      <button type="button" role="tab" aria-selected={source === "mic"} disabled={recording} onclick={() => (source = "mic")}>Mikrofon</button>
      <button type="button" role="tab" aria-selected={source === "desktop"} disabled={recording} onclick={() => (source = "desktop")}>Desktop-Sound</button>
    </div>
  </div>
  <label class="dev">
    {source === "mic" ? "Mikrofon" : "Was dieses Gerät abspielt"}
    <select bind:value={device} disabled={recording}>
      {#each list as d (d)}<option>{d}</option>{/each}
    </select>
  </label>
  <div class="rec">
    <button class="btn btn-primary big" type="button" disabled={busy || !device} onclick={toggle}>
      {recording ? "Stoppen und speichern" : "Aufnahme starten"}
    </button>
    {#if recording}
      <span class="badge red"><span class="dot ping" aria-hidden="true"></span>Aufnahme {clock(seconds)}</span>
    {/if}
  </div>
  {#if source === "desktop"}
    <p class="muted hint">Nimmt auf, was über das gewählte Gerät läuft, z.B. ein Video im Browser. Ist gerade nichts zu hören, bleibt die Aufnahme leer.</p>
  {/if}
</section>

{#if recent.length}
  <section class="card">
    <div class="card-head"><h2>Gerade aufgenommen</h2></div>
    <ul class="list">
      {#each recent as s (s.id)}
        <li>
          <div class="body"><input aria-label="Name" bind:value={s.name} /></div>
          <button class="btn" type="button" onclick={() => play(s)}>Abspielen</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .dev {
    display: grid;
    gap: 0.375rem;
    font-size: 0.8125rem;
    color: var(--label-2);
    max-width: 26rem;
  }
  .rec {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin-top: 1rem;
  }
  .big {
    min-height: 44px;
    padding-inline: 1.5rem;
  }
  .hint {
    font-size: 0.8125rem;
    margin-bottom: 0;
  }
  .list li {
    align-items: center;
  }
  .list input {
    width: 100%;
  }
  .list > li + li::before {
    left: 0;
  }
</style>
