<script lang="ts">
  import { accelerator, hotkeyOwner, prettyKey, toast } from "./app.svelte";

  let { value = $bindable(""), label }: { value: string; label: string } = $props();
  let listening = $state(false);

  function onkeydown(e: KeyboardEvent) {
    if (!listening) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.code === "Escape") return (listening = false);
    if (e.code === "Backspace" || e.code === "Delete") {
      value = "";
      listening = false;
      return;
    }
    const acc = accelerator(e);
    if (!acc) return;
    const owner = hotkeyOwner(acc);
    if (owner && acc !== value) {
      toast(`${prettyKey(acc)} ist schon für „${owner}“ vergeben.`);
      return;
    }
    value = acc;
    listening = false;
  }
</script>

<button
  class="btn hotkey"
  class:listening
  type="button"
  aria-label="{label}: {value ? prettyKey(value) : 'kein Hotkey'}"
  onclick={() => (listening = !listening)}
  onblur={() => (listening = false)}
  {onkeydown}
>
  {#if listening}Taste drücken… (Entf löscht){:else if value}{prettyKey(value)}{:else}<span class="muted">Kein Hotkey</span>{/if}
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
