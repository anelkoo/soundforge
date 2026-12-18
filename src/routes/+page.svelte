<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount, untrack } from "svelte";
  import { app, applyHotkeys, importFiles, load, pills, scheduleSave, toggleFx } from "$lib/app.svelte";
  import Soundboard from "$lib/Soundboard.svelte";
  import Voice from "$lib/Voice.svelte";
  import Recorder from "$lib/Recorder.svelte";
  import Settings from "$lib/Settings.svelte";

  const views = [
    { id: "board", label: "Soundboard", icon: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" },
    { id: "voice", label: "Stimme", icon: "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3" },
    { id: "rec", label: "Recorder", icon: "M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z" },
    { id: "audio", label: "Audio", icon: "M4 7h10M18 7h2M4 17h4M12 17h8M14 5v4M8 15v4" },
  ] as const;
  let view = $state<(typeof views)[number]["id"]>("board");
  let dragging = $state(false);
  let level = $state(0);

  onMount(() => {
    load().then(() => {
      if (!app.running) view = "audio";
    });
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      const t = e.payload.type;
      dragging = t === "enter" || t === "over";
      if (t === "drop") importFiles(e.payload.paths);
    });
    // Level meter: peak since the last poll, smoothed on the way down.
    const meter = setInterval(async () => {
      if (!app.running) return (level = 0);
      const peak = await invoke<number>("get_level").catch(() => 0);
      level = Math.max(peak, level * 0.7);
    }, 80);
    return () => {
      unlisten.then((f) => f());
      clearInterval(meter);
    };
  });

  // Persist every change.
  $effect(() => {
    JSON.stringify(app.cfg);
    untrack(scheduleSave);
  });

  // Re-register global hotkeys when any of them changes.
  $effect(() => {
    if (!app.loaded) return;
    JSON.stringify([app.cfg.hotkeys, app.cfg.sounds.map((s) => s.hotkey)]);
    untrack(applyHotkeys);
  });

  $effect(() => {
    view;
    pills();
  });

  const meterPct = $derived(Math.min(100, Math.round(Math.sqrt(level) * 100)));
</script>

<div class="shell">
  <header class="sidebar glow">
    <p class="logo">Soundforge</p>
    <nav class="nav" aria-label="Hauptnavigation">
      {#each views as v (v.id)}
        <button type="button" aria-current={view === v.id ? "page" : undefined} onclick={() => (view = v.id)}>
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d={v.icon} /></svg>{v.label}
        </button>
      {/each}
    </nav>
    <div class="status">
      <button class="btn fx" class:on={app.fxActive} type="button" aria-pressed={app.cfg.fxOn} onclick={toggleFx}>
        Stimmeffekt {app.fxActive ? "an" : "aus"}
      </button>
      <div class="meter" role="meter" aria-label="Mikrofonpegel" aria-valuemin="0" aria-valuemax="100" aria-valuenow={meterPct}>
        <span style:width="{meterPct}%"></span>
      </div>
      {#if app.running}
        <span class="badge green"><span class="dot ping" aria-hidden="true"></span>Live</span>
      {:else}
        <button class="badge red linkish" type="button" onclick={() => (view = "audio")}><span class="dot" aria-hidden="true"></span>Audio aus</button>
      {/if}
    </div>
  </header>

  <main class="main">
    {#if view === "board"}<Soundboard />{:else if view === "voice"}<Voice />{:else if view === "rec"}<Recorder />{:else}<Settings />{/if}
  </main>
</div>

{#if dragging}
  <div class="drop" aria-hidden="true"><p>Loslassen zum Importieren</p></div>
{/if}

<style>
  .nav button {
    border: 0;
    background: none;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .status {
    margin-top: auto;
    display: grid;
    gap: 0.625rem;
    padding: 0 0.25rem 0.25rem;
  }
  .fx.on {
    background: var(--grad);
    color: #fff;
    font-weight: 600;
  }
  .meter {
    height: 6px;
    border-radius: 99px;
    background: var(--track);
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--fill);
    border-radius: 99px;
    transition: width 80ms linear;
  }
  .linkish {
    border: 0;
    font: inherit;
    font-size: 0.8125rem;
    cursor: pointer;
    background: none;
    justify-self: start;
  }
  .drop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.45);
    border: 3px dashed var(--fill);
    pointer-events: none;
  }
  .drop p {
    font-size: 1.25rem;
    font-weight: 600;
    color: #fff;
  }
  @media (max-width: 734px) {
    .status {
      display: none;
    }
  }
</style>
