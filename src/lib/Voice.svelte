<script lang="ts">
  import { app, builtinPresets, choosePreset, prettyKey, sendFx, toast, toggleFx, uid, type Fx } from "./app.svelte";

  let saveDialog: HTMLDialogElement;
  let presetName = $state("");

  const presets = $derived([...builtinPresets, ...app.cfg.customPresets]);
  const isCustom = (id: string) => app.cfg.customPresets.some((p) => p.id === id);

  type Slider = { key: keyof Fx; label: string; min: number; max: number; step: number; fmt: (v: number) => string };
  const off = (f: (v: number) => string) => (v: number) => (v === 0 ? "aus" : f(v));
  const pct = (v: number) => `${Math.round(v * 100)} %`;
  const groups: { title: string; sliders: Slider[] }[] = [
    {
      title: "Tonhöhe",
      sliders: [{ key: "pitch", label: "Halbtöne", min: -12, max: 12, step: 1, fmt: off((v) => (v > 0 ? `+${v}` : `${v}`)) }],
    },
    {
      title: "Filter",
      sliders: [
        { key: "hp", label: "Tiefen weg ab", min: 0, max: 1500, step: 10, fmt: off((v) => `${v} Hz`) },
        { key: "lp", label: "Höhen weg ab", min: 0, max: 12000, step: 100, fmt: off((v) => `${v} Hz`) },
      ],
    },
    {
      title: "Roboter und Verzerrung",
      sliders: [
        { key: "robot", label: "Roboter", min: 0, max: 200, step: 1, fmt: off((v) => `${v} Hz`) },
        { key: "drive", label: "Verzerrung", min: 0, max: 1, step: 0.01, fmt: off(pct) },
        { key: "bits", label: "Bitcrusher", min: 0, max: 16, step: 1, fmt: off((v) => `${v} Bit`) },
      ],
    },
    {
      title: "Echo und Hall",
      sliders: [
        { key: "echoMix", label: "Echo", min: 0, max: 1, step: 0.01, fmt: off(pct) },
        { key: "echoMs", label: "Echo-Abstand", min: 30, max: 1000, step: 10, fmt: (v) => `${v} ms` },
        { key: "echoFeedback", label: "Wiederholungen", min: 0, max: 0.95, step: 0.01, fmt: pct },
        { key: "reverbMix", label: "Hall", min: 0, max: 1, step: 0.01, fmt: off(pct) },
        { key: "reverbSize", label: "Raumgröße", min: 0, max: 1, step: 0.01, fmt: pct },
      ],
    },
  ];

  function changed() {
    app.cfg.presetId = "";
    sendFx();
  }

  function savePreset() {
    const name = presetName.trim();
    if (!name) return;
    const p = { id: uid(), name, fx: { ...app.cfg.fx } };
    app.cfg.customPresets.push(p);
    app.cfg.presetId = p.id;
    presetName = "";
    (window as any).ui?.close(saveDialog);
    toast(`Stimme „${name}“ gespeichert`);
  }

  function deletePreset(id: string) {
    app.cfg.customPresets = app.cfg.customPresets.filter((p) => p.id !== id);
    if (app.cfg.presetId === id) app.cfg.presetId = "";
  }
</script>

<div class="toolbar">
  <div>
    <h1>Stimme</h1>
    <p class="muted">
      {#if app.cfg.hotkeys.ptt}Effekt dauerhaft an, oder nur solange du {prettyKey(app.cfg.hotkeys.ptt)} hältst.{:else}Push-to-Talk-Taste legst du unter Audio fest.{/if}
    </p>
  </div>
  <span class="badge {app.fxActive ? 'green' : ''}"><span class="dot" class:ping={app.fxActive} aria-hidden="true"></span>{app.fxActive ? "Effekt hörbar" : "Effekt aus"}</span>
</div>

<section class="card">
  <button class="switch" type="button" role="switch" aria-checked={app.cfg.fxOn} onclick={toggleFx}>Stimmeffekt dauerhaft an</button>
</section>

<section class="card">
  <div class="card-head"><h2>Stimmen</h2></div>
  <ul class="presets">
    {#each presets as p (p.id)}
      <li>
        <button class="btn preset" class:active={app.cfg.presetId === p.id} type="button" aria-pressed={app.cfg.presetId === p.id} onclick={() => choosePreset(p)}>{p.name}</button>
        {#if isCustom(p.id)}
          <button class="btn btn-icon del" type="button" aria-label="Stimme {p.name} löschen" onclick={() => deletePreset(p.id)}>
            <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
          </button>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<section class="card">
  <div class="card-head">
    <h2>Eigene Stimme mischen</h2>
    <button class="btn" type="button" onclick={() => saveDialog.showModal()}>Als Stimme speichern</button>
  </div>
  <div class="groups">
    {#each groups as g (g.title)}
      <fieldset>
        <legend>{g.title}</legend>
        {#each g.sliders as s (s.key)}
          <label>
            <span class="lbl"><span>{s.label}</span><span class="muted val">{s.fmt(app.cfg.fx[s.key])}</span></span>
            <input type="range" min={s.min} max={s.max} step={s.step} bind:value={app.cfg.fx[s.key]} oninput={changed} />
          </label>
        {/each}
      </fieldset>
    {/each}
  </div>
</section>

<dialog bind:this={saveDialog} aria-labelledby="save-title">
  <h2 id="save-title">Stimme speichern</h2>
  <label class="name">Name <input bind:value={presetName} onkeydown={(e) => e.key === "Enter" && savePreset()} /></label>
  <div class="row">
    <button class="btn" type="button" data-close>Abbrechen</button>
    <button class="btn btn-primary" type="button" disabled={!presetName.trim()} onclick={savePreset}>Speichern</button>
  </div>
</dialog>

<style>
  .presets {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .presets li {
    display: flex;
    align-items: center;
  }
  .preset.active {
    background: var(--grad);
    color: #fff;
    font-weight: 600;
  }
  .del {
    width: 28px;
    min-height: 28px;
    margin-left: -0.25rem;
    background: transparent;
    box-shadow: none;
  }
  .groups {
    display: grid;
    gap: 1rem;
    grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr));
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 0.5rem;
    align-content: start;
  }
  legend {
    font-weight: 600;
    font-size: 0.8125rem;
    margin-bottom: 0.25rem;
  }
  label {
    display: grid;
    gap: 0.25rem;
    font-size: 0.8125rem;
  }
  .lbl {
    display: flex;
    justify-content: space-between;
  }
  .val {
    font-variant-numeric: tabular-nums;
  }
  .name {
    color: var(--label-2);
  }
</style>
