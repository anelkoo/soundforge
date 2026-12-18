<script lang="ts">
  import { accelerator, hotkeyOwner, prettyKey, toast } from "./app.svelte";

  let { value = $bindable(""), label }: { value: string; label: string } = $props();
  let listening = $state(false);
  /** Combination seen so far; saved once every key is released. */
  let combo = $state("");
  const held = new Set<string>();

  function start() {
    listening = !listening;
    combo = "";
    held.clear();
  }

  function onkeydown(e: KeyboardEvent) {
    if (!listening) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (e.code === "Escape") return (listening = false);
    if ((e.code === "Backspace" || e.code === "Delete") && held.size === 0) {
      value = "";
      listening = false;
      return;
    }
    held.add(e.code);
    combo = accelerator(e) ?? combo;
  }

  function onkeyup(e: KeyboardEvent) {
    if (!listening) return;
    e.preventDefault();
    held.delete(e.code);
    if (held.size > 0 || !combo) return;
    const owner = hotkeyOwner(combo);
    if (owner && combo !== value) {
      toast(`${prettyKey(combo)} ist schon für „${owner}“ vergeben.`);
      combo = "";
      return;
    }
    value = combo;
    listening = false;
  }
</script>

<button
  class="btn hotkey"
  class:listening
  type="button"
  aria-label="{label}: {value ? prettyKey(value) : 'kein Hotkey'}"
  onclick={start}
  onblur={() => (listening = false)}
  {onkeydown}
  {onkeyup}
>
  {#if listening}{combo ? prettyKey(combo) : "Tasten drücken… (Entf löscht)"}{:else if value}{prettyKey(value)}{:else}<span class="muted">Kein Hotkey</span>{/if}
</button>

<style>
  .hotkey {
    min-width: 9rem;
    font-variant-numeric: tabular-nums;
    font-size: 0.8125rem;
  }
  .listening {
    outline: 2px solid var(--fill);
    outline-offset: 1px;
  }
</style>
