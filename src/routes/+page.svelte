<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  type Devices = { inputs: string[]; outputs: string[] };

  let devices = $state<Devices>({ inputs: [], outputs: [] });
  let input = $state("");
  let output = $state("");
  let running = $state(false);
  let error = $state("");

  async function load() {
    try {
      devices = await invoke<Devices>("list_devices");
      input ||= devices.inputs[0] ?? "";
      output ||= devices.outputs.find((o) => o.includes("CABLE Input")) ?? devices.outputs[0] ?? "";
    } catch (e) {
      error = String(e);
    }
  }

  async function toggle() {
    error = "";
    try {
      if (running) {
        await invoke("stop_passthrough");
        running = false;
      } else {
        await invoke("start_passthrough", { input, output });
        running = true;
      }
    } catch (e) {
      error = String(e);
    }
  }

  load();
</script>

<main>
  <h1>Soundforge</h1>

  <label>
    Microphone
    <select bind:value={input} disabled={running}>
      {#each devices.inputs as d}<option>{d}</option>{/each}
    </select>
  </label>

  <label>
    Output (pick "CABLE Input" for other apps, headphones to hear yourself)
    <select bind:value={output} disabled={running}>
      {#each devices.outputs as d}<option>{d}</option>{/each}
    </select>
  </label>

  <button onclick={toggle} disabled={!input || !output}>
    {running ? "Stop" : "Start passthrough"}
  </button>

  {#if error}<p class="error">{error}</p>{/if}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
    background: #111;
    color: #eee;
  }
  main {
    max-width: 520px;
    margin: 48px auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 0 16px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 14px;
    color: #aaa;
  }
  select,
  button {
    font: inherit;
    font-size: 15px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid #333;
    background: #1c1c1c;
    color: #eee;
  }
  button {
    background: #eee;
    color: #111;
    font-weight: 600;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .error {
    color: #ff6b6b;
  }
</style>
