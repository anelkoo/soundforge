<script lang="ts">
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import { app, hasCable, isLinux, micName, refreshDevices, sendMix, startEngine, stopEngine, toast } from "./app.svelte";
  import HotkeyInput from "./HotkeyInput.svelte";

  let autostart = $state(false);
  const root = document.documentElement;
  let dark = $state(root.classList.contains("dark"));
  let calm = $state(root.classList.contains("calm"));

  onMount(async () => {
    autostart = await isEnabled().catch(() => false);
  });

  async function toggleAutostart() {
    try {
      autostart ? await disable() : await enable();
      autostart = !autostart;
    } catch (e) {
      toast(String(e));
    }
  }

  async function rescan() {
    await refreshDevices();
    toast("Geräteliste aktualisiert");
  }

  // ui.js handles data-switch clicks; read the new state right after.
  const syncDesign = () => requestAnimationFrame(() => {
    dark = root.classList.contains("dark");
    calm = root.classList.contains("calm");
  });

  const pct = (v: number) => `${Math.round(v * 100)} %`;
</script>

<div class="toolbar">
  <div>
    <h1>Audio</h1>
    <p class="muted">Geräte, Pegel, Hotkeys.</p>
  </div>
  <button class="btn" type="button" onclick={rescan}>Geräte neu suchen</button>
</div>

{#if !hasCable() && isLinux}
  <section class="hero">
    <div>
      <h2>Virtuelles Mikrofon fehlt</h2>
      <p>Soundforge legt „Soundforge-Mic“ beim Start über <code>pactl</code> an. Installiere <code>pipewire-pulse</code> oder <code>pulseaudio-utils</code> und starte Soundforge neu.</p>
    </div>
  </section>
{:else if !hasCable()}
  <section class="hero">
    <div>
      <h2>Virtuelles Kabel fehlt</h2>
      <p>Damit Discord, Games & Co. deine Stimme hören, brauchst du VB-Audio Virtual Cable (kostenlos). Nach der Installation Windows neu starten und hier „Geräte neu suchen“.</p>
    </div>
    <button class="btn" type="button" onclick={() => openUrl("https://vb-audio.com/Cable/")}>VB-Cable holen</button>
  </section>
{/if}

<section class="card">
  <div class="card-head">
    <h2>Geräte</h2>
    {#if app.running}
      <span class="badge green"><span class="dot ping" aria-hidden="true"></span>Live, {app.rate / 1000} kHz</span>
    {:else}
      <span class="badge red"><span class="dot" aria-hidden="true"></span>Aus</span>
    {/if}
  </div>
  <div class="form">
    <label>
      Mikrofon
      <select bind:value={app.cfg.input} onchange={startEngine}>
        {#each app.devices.inputs as d (d)}<option>{d}</option>{/each}
      </select>
    </label>
    <label>
      Ausgang für andere Apps (in Discord dann „{micName}“ als Mikrofon wählen)
      <select bind:value={app.cfg.output} onchange={startEngine}>
        {#each app.devices.outputs as d (d)}<option>{d}</option>{/each}
      </select>
    </label>
    <label>
      Mithören über
      <select bind:value={app.cfg.monitor} onchange={() => { app.cfg.monitorSet = true; startEngine(); }}>
        <option value="">Aus</option>
        {#each app.devices.outputs.filter((o) => o !== app.cfg.output) as d (d)}<option>{d}</option>{/each}
      </select>
    </label>
  </div>
  {#if app.engineError}<p class="error" role="alert">{app.engineError}</p>{/if}
  <div class="row end">
    {#if app.running}
      <button class="btn" type="button" onclick={stopEngine}>Audio stoppen</button>
    {:else}
      <button class="btn" type="button" onclick={startEngine}>Audio starten</button>
    {/if}
  </div>
</section>

<section class="card">
  <div class="card-head"><h2>Pegel</h2></div>
  <div class="form">
    <label>
      <span class="lbl"><span>Mikrofon-Verstärkung</span><span class="muted">{pct(app.cfg.mix.micGain)}</span></span>
      <input type="range" min="0" max="3" step="0.05" bind:value={app.cfg.mix.micGain} oninput={sendMix} />
    </label>
    <label>
      <span class="lbl"><span>Rauschsperre (schluckt Hintergrundgeräusche)</span><span class="muted">{app.cfg.mix.gate === 0 ? "aus" : pct(app.cfg.mix.gate * 10)}</span></span>
      <input type="range" min="0" max="0.1" step="0.002" bind:value={app.cfg.mix.gate} oninput={sendMix} />
    </label>
    <label>
      <span class="lbl"><span>Soundboard-Lautstärke</span><span class="muted">{pct(app.cfg.mix.soundsVolume)}</span></span>
      <input type="range" min="0" max="1.5" step="0.05" bind:value={app.cfg.mix.soundsVolume} oninput={sendMix} />
    </label>
  </div>
  <div class="switches">
    <button class="switch" type="button" role="switch" aria-checked={app.cfg.mix.voiceOn} onclick={() => { app.cfg.mix.voiceOn = !app.cfg.mix.voiceOn; sendMix(); }}>Stimme an andere Apps senden</button>
    <button class="switch" type="button" role="switch" aria-checked={app.cfg.mix.monitorVoice} onclick={() => { app.cfg.mix.monitorVoice = !app.cfg.mix.monitorVoice; sendMix(); }}>Eigene Stimme mithören</button>
    <button class="switch" type="button" role="switch" aria-checked={app.cfg.mix.monitorSounds} onclick={() => { app.cfg.mix.monitorSounds = !app.cfg.mix.monitorSounds; sendMix(); }}>Sounds mithören</button>
  </div>
</section>

<section class="card">
  <div class="card-head"><h2>Hotkeys</h2></div>
  <p class="muted small">Funktionieren auch, wenn Soundforge im Hintergrund ist. Nimm Tasten mit Strg/Alt oder F-Tasten, sonst fehlen sie beim Tippen.</p>
  <div class="keys">
    <span>Alle Sounds stoppen</span>
    <HotkeyInput label="Alle Sounds stoppen" bind:value={app.cfg.hotkeys.stopAll} />
    <span>Stimmeffekt an/aus</span>
    <HotkeyInput label="Stimmeffekt an/aus" bind:value={app.cfg.hotkeys.fxToggle} />
    <span>Push-to-Talk-Effekt (halten)</span>
    <HotkeyInput label="Push-to-Talk-Effekt" bind:value={app.cfg.hotkeys.ptt} />
  </div>
</section>

<section class="card">
  <div class="card-head"><h2>App</h2></div>
  <div class="switches">
    <button class="switch" type="button" role="switch" aria-checked={autostart} onclick={toggleAutostart}>Mit Windows starten (im Tray)</button>
    <button class="switch" type="button" role="switch" aria-checked={dark} data-switch="dark" onclick={syncDesign}>Dunkles Design</button>
    <button class="switch" type="button" role="switch" aria-checked={calm} data-switch="calm" onclick={syncDesign}>Schlichte Ansicht</button>
  </div>
  <p class="muted small">Fenster schließen lässt Soundforge im Tray weiterlaufen. Beenden über das Tray-Symbol.</p>
</section>

<style>
  .form {
    display: grid;
    gap: 0.875rem;
  }
  .form label {
    display: grid;
    gap: 0.375rem;
    font-size: 0.8125rem;
    color: var(--label-2);
  }
  .lbl {
    display: flex;
    justify-content: space-between;
    color: var(--label);
  }
  .switches {
    margin-top: 0.75rem;
  }
  .keys {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.5rem 1rem;
    align-items: center;
  }
  .small {
    font-size: 0.8125rem;
  }
  .end {
    justify-content: flex-end;
    margin-top: 0.75rem;
  }
  .error {
    color: var(--red);
    font-size: 0.875rem;
  }
</style>
