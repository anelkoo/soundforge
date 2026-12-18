<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { app, applyHotkeys, duplicate, importFiles, pills, play, removeSound, stopAll, toast, type Sound } from "./app.svelte";
  import HotkeyInput from "./HotkeyInput.svelte";
  import Trim from "./Trim.svelte";

  let query = $state("");
  let tab = $state("Alle");
  let editing = $state<Sound | null>(null);
  let dialog: HTMLDialogElement;
  let confirmDelete: HTMLDialogElement;

  const tabs = $derived(["Alle", "Favoriten", ...app.cfg.categories]);
  const shown = $derived(
    app.cfg.sounds.filter(
      (s) =>
        (tab === "Alle" || (tab === "Favoriten" ? s.favorite : s.category === tab)) &&
        s.name.toLowerCase().includes(query.trim().toLowerCase()),
    ),
  );

  $effect(() => {
    tabs.length;
    tab;
    pills();
  });

  async function pick() {
    const files = await open({
      multiple: true,
      filters: [{ name: "Audio", extensions: ["mp3", "wav", "ogg", "flac", "m4a", "aac", "opus", "webm"] }],
    });
    if (files) await importFiles(files);
  }

  function edit(s: Sound) {
    editing = s;
    dialog.showModal();
  }

  let newCategory = $state("");
  function addCategory() {
    const c = newCategory.trim();
    if (c && !app.cfg.categories.includes(c)) app.cfg.categories.push(c);
    if (editing && c) editing.category = c;
    newCategory = "";
  }

  function closeEdit() {
    (window as any).ui?.close(dialog);
    applyHotkeys();
  }
</script>

<div class="toolbar">
  <div>
    <h1>Soundboard</h1>
    <p class="muted">Klicken spielt ab. Mehrere Sounds laufen gleichzeitig.</p>
  </div>
  <div class="row">
    <button class="btn" type="button" onclick={stopAll}>Alle stoppen</button>
    <button class="btn btn-primary" type="button" onclick={pick}>Sounds importieren</button>
  </div>
</div>

<div class="row filter">
  <input type="search" placeholder="Suchen" aria-label="Sounds suchen" bind:value={query} />
  <div class="tabs" role="tablist" aria-label="Kategorie">
    {#each tabs as t (t)}
      <button type="button" role="tab" aria-selected={tab === t} onclick={() => (tab = t)}>{t}</button>
    {/each}
  </div>
</div>

{#if app.cfg.sounds.length === 0}
  <section class="card empty">
    <h2>Noch keine Sounds</h2>
    <p class="muted">Zieh Audiodateien (MP3, WAV, OGG, FLAC) ins Fenster, importiere sie über den Button oder nimm im Recorder etwas auf.</p>
  </section>
{:else if shown.length === 0}
  <p class="muted">Nichts gefunden.</p>
{:else}
  <ul class="tiles">
    {#each shown as s (s.id)}
      <li class="card glow tile">
        <button class="play stretch" type="button" onclick={() => play(s)} aria-label="{s.name} abspielen">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
        </button>
        <h3>{s.name}</h3>
        <p class="muted meta">
          {s.category || "Ohne Kategorie"}{#if s.start || s.end} · geschnitten{/if}{#if s.hotkey} · <kbd>{s.hotkey.split("+").map((k) => k.replace(/^Key|^Digit/, "")).join("+")}</kbd>{/if}
        </p>
        <div class="actions">
          <button
            class="btn btn-icon"
            type="button"
            aria-label={s.favorite ? "Favorit entfernen" : "Als Favorit markieren"}
            aria-pressed={s.favorite}
            onclick={() => (s.favorite = !s.favorite)}
          >
            <svg class="icon" class:fav={s.favorite} viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 3l2.7 5.6 6.2.9-4.5 4.3 1.1 6.1L12 17l-5.5 2.9 1.1-6.1L3.1 9.5l6.2-.9z" />
            </svg>
          </button>
          <button class="btn btn-icon" type="button" aria-label="{s.name} bearbeiten" onclick={() => edit(s)}>
            <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16zM13 7l4 4" /></svg>
          </button>
        </div>
      </li>
    {/each}
  </ul>
{/if}

<dialog class="wide" bind:this={dialog} aria-labelledby="edit-title">
  {#if editing}
    <h2 id="edit-title">Sound bearbeiten</h2>
    <div class="form">
      <label>Name <input bind:value={editing.name} /></label>
      <label>
        Kategorie
        <select bind:value={editing.category}>
          <option value="">Ohne Kategorie</option>
          {#each app.cfg.categories as c (c)}<option>{c}</option>{/each}
        </select>
      </label>
      <div class="row">
        <input placeholder="Neue Kategorie" aria-label="Neue Kategorie" bind:value={newCategory} onkeydown={(e) => e.key === "Enter" && addCategory()} />
        <button class="btn" type="button" onclick={addCategory}>Anlegen</button>
      </div>
      <label>
        Lautstärke {Math.round(editing.volume * 100)} %
        <input type="range" min="0" max="2" step="0.05" bind:value={editing.volume} />
      </label>
      {#key editing.id}<Trim sound={editing} />{/key}
      <div class="field">
        <span>Hotkey</span>
        <HotkeyInput label="Hotkey" bind:value={editing.hotkey} />
      </div>
    </div>
    <div class="row">
      <button class="btn btn-danger" type="button" onclick={() => confirmDelete.showModal()}>Löschen</button>
      <span class="spacer"></span>
      <button
        class="btn"
        type="button"
        onclick={() => {
          if (!editing) return;
          const copy = duplicate(editing);
          toast(`„${copy.name}“ angelegt. Beide nutzen dieselbe Datei.`);
          editing = copy;
        }}>Kopie anlegen</button
      >
      <button class="btn btn-primary" type="button" onclick={closeEdit}>Fertig</button>
    </div>
  {/if}
</dialog>

<dialog bind:this={confirmDelete} role="alertdialog" aria-labelledby="del-title">
  <h2 id="del-title">„{editing?.name}“ löschen?</h2>
  <p class="muted">Die Datei wird aus Soundforge entfernt. Das Original, aus dem du importiert hast, bleibt.</p>
  <div class="row">
    <!-- svelte-ignore a11y_autofocus -->
    <button class="btn" type="button" data-close autofocus>Abbrechen</button>
    <button
      class="btn btn-danger"
      type="button"
      data-close
      onclick={async () => {
        if (editing) await removeSound(editing);
        dialog.close();
        editing = null;
      }}>Löschen</button
    >
  </div>
</dialog>

<style>
  .filter {
    justify-content: space-between;
  }
  .filter input {
    flex: 1 1 12rem;
    max-width: 20rem;
  }
  .tiles {
    list-style: none;
    margin: 1.25rem 0 0;
    padding: 0;
    display: grid;
    gap: 0.75rem;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding: 0.875rem 1rem;
    min-height: 7.5rem;
  }
  .tile h3 {
    margin: 0.5rem 0 0;
    font-size: 0.9375rem;
    overflow-wrap: anywhere;
  }
  .meta {
    margin: 0;
    font-size: 0.75rem;
  }
  .play {
    width: 2.25rem;
    height: 2.25rem;
    border: 0;
    border-radius: 50%;
    background: var(--grad);
    color: #fff;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .play:active {
    transform: scale(0.94);
  }
  .play .icon {
    fill: currentColor;
    stroke: none;
  }
  .actions {
    position: absolute;
    top: 0.5rem;
    right: 0.5rem;
    z-index: 3;
    display: flex;
    gap: 0.25rem;
  }
  .actions .btn-icon {
    width: 30px;
    min-height: 30px;
    background: transparent;
    box-shadow: none;
  }
  .fav {
    color: #f5b400;
    fill: currentColor;
  }
  kbd {
    font-family: var(--mono);
    font-size: 0.6875rem;
  }
  .empty h2 {
    margin-top: 0;
  }
  .form {
    display: grid;
    gap: 0.75rem;
  }
  .form label,
  .field {
    display: grid;
    gap: 0.375rem;
    font-size: 0.8125rem;
    color: var(--label-2);
  }
  .form .row input {
    flex: 1;
  }
  .wide {
    width: min(30rem, calc(100vw - 2rem));
  }
  .spacer {
    flex: 1;
  }
</style>
