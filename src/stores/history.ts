import { create } from "zustand";
import { api } from "../lib/tauri";
import type { TranslationRecord } from "../lib/types";

interface HistoryState {
  recent: TranslationRecord[];
  all: TranslationRecord[];
  refreshRecent: () => Promise<void>;
  refreshAll: (query?: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  clearAll: () => Promise<void>;
}

let latestSearch = 0;

export const useHistoryStore = create<HistoryState>((set) => ({
  recent: [],
  all: [],
  refreshRecent: async () => {
    try {
      const list = await api.getHistory(8, 0, "");
      set({ recent: list });
    } catch (e) {
      console.error(e);
    }
  },
  refreshAll: async (query = "") => {
    const search = ++latestSearch;
    const list = await api.getHistory(500, 0, query);
    if (search === latestSearch) set({ all: list });
  },
  remove: async (id) => {
    await api.deleteHistory(id);
  },
  clearAll: async () => {
    await api.clearHistory();
  },
}));
