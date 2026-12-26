import { create } from "zustand";
import { api } from "../lib/tauri";
import { DEFAULT_CONFIG, type UserConfig } from "../lib/types";

interface SettingsState {
  config: UserConfig;
  loaded: boolean;
  load: () => Promise<void>;
  save: (patch: Partial<UserConfig>) => Promise<void>;
}

export const useSettingsStore = create<SettingsState>((set) => ({
  config: DEFAULT_CONFIG,
  loaded: false,
  load: async () => {
    try {
      const cfg = await api.getSettings();
      set({ config: { ...DEFAULT_CONFIG, ...cfg }, loaded: true });
    } catch {
      set({ config: DEFAULT_CONFIG, loaded: true });
    }
  },
  save: async (patch) => {
    const next = { ...DEFAULT_CONFIG, ...await api.getSettings(), ...patch };
    await api.saveSettings(next);
    set({ config: next });
  },
}));
