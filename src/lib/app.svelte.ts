import { invoke } from "@tauri-apps/api/core";
import { register, unregisterAll } from "@tauri-apps/plugin-global-shortcut";

export type Fx = {
  pitch: number;
  hp: number;
  lp: number;
  robot: number;
  drive: number;
  bits: number;
  echoMs: number;
  echoFeedback: number;
  echoMix: number;
  reverbMix: number;
  reverbSize: number;
};

export type Sound = {
  id: string;
  file: string;
  name: string;
  category: string;
  volume: number;
  hotkey: string;
  favorite: boolean;
  /** Trim in seconds; 0 = from the start / to the end. The file stays whole. */
  start?: number;
  end?: number;
};

export type Preset = { id: string; name: string; fx: Fx };

export type Mix = {
  micGain: number;
  gate: number;
  soundsVolume: number;
  voiceOn: boolean;
  monitorVoice: boolean;
  monitorSounds: boolean;
};

export type Config = {
  input: string;
  output: string;
  monitor: string;
  /** True once the user picked "Mithören" themselves (including "Aus"). */
  monitorSet: boolean;
  mix: Mix;
  fxOn: boolean;
  presetId: string;
  fx: Fx;
  customPresets: Preset[];
  sounds: Sound[];
  categories: string[];
  hotkeys: { stopAll: string; fxToggle: string; ptt: string };
};

export const noFx: Fx = {
  pitch: 0, hp: 0, lp: 0, robot: 0, drive: 0, bits: 0,
  echoMs: 250, echoFeedback: 0.4, echoMix: 0, reverbMix: 0, reverbSize: 0.6,
};

const fx = (p: Partial<Fx>): Fx => ({ ...noFx, ...p });

export const builtinPresets: Preset[] = [
  { id: "clean", name: "Ohne Effekt", fx: fx({}) },
  { id: "robot", name: "Roboter", fx: fx({ robot: 55, hp: 150, drive: 0.15 }) },
  { id: "deep", name: "Tief", fx: fx({ pitch: -5, lp: 7000 }) },
  { id: "chipmunk", name: "Chipmunk", fx: fx({ pitch: 7, hp: 150 }) },
  { id: "monster", name: "Monster", fx: fx({ pitch: -9, drive: 0.3, reverbMix: 0.25, reverbSize: 0.6 }) },
  { id: "radio", name: "Funkgerät", fx: fx({ hp: 500, lp: 3000, drive: 0.4 }) },
  { id: "phone", name: "Telefon", fx: fx({ hp: 400, lp: 3400, bits: 8 }) },
  { id: "hall", name: "Kathedrale", fx: fx({ reverbMix: 0.6, reverbSize: 0.92 }) },
  { id: "echo", name: "Echo", fx: fx({ echoMs: 280, echoFeedback: 0.45, echoMix: 0.5 }) },
  { id: "alien", name: "Alien", fx: fx({ pitch: 4, robot: 30, echoMs: 120, echoFeedback: 0.3, echoMix: 0.3 }) },
  { id: "demon", name: "Dämon", fx: fx({ pitch: -12, drive: 0.5, bits: 10, reverbMix: 0.3, reverbSize: 0.8 }) },
];

const defaults: Config = {
  input: "",
  output: "",
  monitor: "",
  monitorSet: false,
  mix: { micGain: 1, gate: 0, soundsVolume: 0.8, voiceOn: true, monitorVoice: false, monitorSounds: true },
  fxOn: false,
  presetId: "robot",
  fx: builtinPresets[1].fx,
  customPresets: [],
  sounds: [],
  categories: [],
  hotkeys: { stopAll: "", fxToggle: "", ptt: "" },
};

export const app = $state({
  cfg: structuredClone(defaults),
  loaded: false,
  devices: { inputs: [] as string[], outputs: [] as string[], defaultOutput: null as string | null },
  running: false,
  engineError: "",
  rate: 0,
  /** Effect currently audible (toggle or push-to-talk held). */
  fxActive: false,
  pttHeld: false,
});

export const uid = () => Math.random().toString(36).slice(2, 10);

export function toast(msg: string) {
  (window as any).ui?.toast(msg);
}

export function pills() {
  requestAnimationFrame(() => (window as any).ui?.pills());
}

export const isLinux = navigator.userAgent.includes("Linux");
/** Output that feeds the virtual mic: VB-Cable on Windows, Soundforge's own sink on Linux. */
export const virtualOut = (o: string) => /CABLE Input|Soundforge-Output/i.test(o);
/** Any virtual device: never a place to listen on. */
export const isVirtual = (o: string) => /CABLE|Soundforge-/i.test(o);
/** Name other apps pick as their microphone. */
export const micName = isLinux ? "Soundforge-Mic" : "CABLE Output";
export const hasCable = () => app.devices.outputs.some(virtualOut);

// ---------- config ----------

export async function load() {
  try {
    const json = await invoke<string | null>("load_config");
    if (json) {
      const saved = JSON.parse(json);
      app.cfg = {
        ...structuredClone(defaults),
        ...saved,
        mix: { ...defaults.mix, ...saved.mix },
        fx: { ...noFx, ...saved.fx },
        hotkeys: { ...defaults.hotkeys, ...saved.hotkeys },
      };
    }
  } catch (e) {
    toast(`Einstellungen konnten nicht geladen werden: ${e}`);
  }
  await refreshDevices();
  const { cfg, devices } = app;
  cfg.input ||= devices.inputs[0] ?? "";
  cfg.output ||= devices.outputs.find(virtualOut) ?? devices.outputs[0] ?? "";
  // Hear your own soundboard by default: the Windows default speakers/headphones.
  if (!cfg.monitorSet) {
    const d = devices.defaultOutput;
    cfg.monitor = (d && !isVirtual(d) && d !== cfg.output ? d : devices.outputs.find((o) => !isVirtual(o) && o !== cfg.output)) ?? "";
  }
  app.loaded = true;
  app.fxActive = cfg.fxOn;
  await startEngine();
  await applyHotkeys();
}

let saveTimer: ReturnType<typeof setTimeout>;
export function scheduleSave() {
  if (!app.loaded) return;
  const json = JSON.stringify(app.cfg);
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => invoke("save_config", { json }).catch((e) => toast(`Speichern fehlgeschlagen: ${e}`)), 400);
}

// ---------- engine ----------

export async function refreshDevices() {
  try {
    app.devices = await invoke("list_devices");
  } catch (e) {
    app.engineError = String(e);
  }
}

export async function startEngine() {
  const { cfg } = app;
  if (!cfg.input || !cfg.output) {
    app.running = false;
    app.engineError = "Wähle ein Mikrofon und einen Ausgang.";
    return;
  }
  try {
    app.rate = await invoke<number>("start_engine", {
      input: cfg.input,
      output: cfg.output,
      monitor: cfg.monitor || null,
      mix: cfg.mix,
      fx: cfg.fx,
      fxOn: app.fxActive,
    });
    app.running = true;
    app.engineError = "";
  } catch (e) {
    app.running = false;
    app.engineError = String(e);
  }
}

export async function stopEngine() {
  await invoke("stop_engine");
  app.running = false;
}

export const sendMix = () => invoke("set_mix", { mix: app.cfg.mix });
export const sendFx = () => invoke("set_fx", { fx: app.cfg.fx });

function setFxActive(on: boolean) {
  app.fxActive = on;
  invoke("set_fx_on", { on });
}

export function toggleFx() {
  app.cfg.fxOn = !app.cfg.fxOn;
  setFxActive(app.cfg.fxOn || app.pttHeld);
}

export function choosePreset(p: Preset) {
  app.cfg.presetId = p.id;
  app.cfg.fx = { ...p.fx };
  sendFx();
}

// ---------- sounds ----------

export async function play(s: Sound) {
  try {
    await invoke("play_sound", { id: s.id, file: s.file, volume: s.volume, start: s.start || 0, end: s.end || 0 });
  } catch (e) {
    toast(String(e));
  }
}

/** A second tile for the same file, e.g. to keep the whole clip next to a cut. */
export function duplicate(s: Sound, name = `${s.name} (Kopie)`) {
  const copy = { ...$state.snapshot(s), id: uid(), name, hotkey: "" };
  app.cfg.sounds.push(copy);
  return app.cfg.sounds[app.cfg.sounds.length - 1];
}

export const stopAll = () => invoke("stop_all");

export async function importFiles(paths: string[]) {
  let added = 0;
  for (const path of paths) {
    try {
      const s = await invoke<{ file: string; name: string }>("import_sound", { path });
      app.cfg.sounds.push({ id: uid(), file: s.file, name: s.name, category: "", volume: 1, hotkey: "", favorite: false });
      added++;
    } catch (e) {
      toast(`Nicht importiert: ${e}`);
    }
  }
  if (added) toast(added === 1 ? "1 Sound importiert" : `${added} Sounds importiert`);
}

export async function removeSound(s: Sound) {
  // Copies (e.g. a cut and the whole clip) share one file: delete it only with the last one.
  if (!app.cfg.sounds.some((x) => x.id !== s.id && x.file === s.file))
    await invoke("delete_sound", { file: s.file }).catch(() => {});
  app.cfg.sounds = app.cfg.sounds.filter((x) => x.id !== s.id);
  await applyHotkeys();
}

// ---------- hotkeys ----------

const names: Record<string, string> = { Control: "Strg", Space: "Leertaste", Escape: "Esc" };

/**
 * Letters and digits by what the key says on your layout (Z on a German keyboard is Z),
 * because Windows matches hotkeys by virtual key, not by position. Everything else by code.
 */
function keyName(e: KeyboardEvent) {
  const k = e.key.length === 1 ? e.key.toUpperCase() : "";
  if (/^[A-Z]$/.test(k) && e.code.startsWith("Key")) return `Key${k}`;
  if (/^[0-9]$/.test(k) && e.code.startsWith("Digit")) return `Digit${k}`;
  return e.code;
}

/** KeyboardEvent -> accelerator like "Ctrl+Shift+KeyA". Undefined for a lone modifier. */
export function accelerator(e: KeyboardEvent): string | undefined {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  return [...mods, keyName(e)].join("+");
}

export function prettyKey(acc: string) {
  return acc
    .split("+")
    .map((k) => names[k] ?? k.replace(/^Key|^Digit/, "").replace(/^Numpad/, "Num "))
    .join(" + ");
}

let applying = Promise.resolve();
export function applyHotkeys() {
  applying = applying.then(doApply, doApply);
  return applying;
}

async function doApply() {
  await unregisterAll().catch(() => {});
  const { hotkeys, sounds } = app.cfg;
  const bind = async (acc: string, label: string, onPress: () => void, onRelease?: () => void) => {
    if (!acc) return;
    try {
      await register(acc, (e) => {
        if (e.state === "Pressed") onPress();
        else onRelease?.();
      });
    } catch (err) {
      toast(`Hotkey ${prettyKey(acc)} für „${label}“ geht nicht: ${err}`);
    }
  };
  await bind(hotkeys.stopAll, "Alle stoppen", stopAll);
  await bind(hotkeys.fxToggle, "Effekt an/aus", toggleFx);
  await bind(
    hotkeys.ptt,
    "Push-to-Talk",
    () => {
      app.pttHeld = true;
      setFxActive(true);
    },
    () => {
      app.pttHeld = false;
      setFxActive(app.cfg.fxOn);
    },
  );
  for (const s of sounds) await bind(s.hotkey, s.name, () => play(s));
}

/** Every hotkey in use except the one being edited, to warn about duplicates. */
export function hotkeyOwner(acc: string): string | undefined {
  const { hotkeys, sounds } = app.cfg;
  if (!acc) return;
  if (hotkeys.stopAll === acc) return "Alle stoppen";
  if (hotkeys.fxToggle === acc) return "Effekt an/aus";
  if (hotkeys.ptt === acc) return "Push-to-Talk";
  return sounds.find((s) => s.hotkey === acc)?.name;
}
