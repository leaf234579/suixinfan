// ========== 翻译结果 ==========
export type TranslationEngine = "google" | "mymemory" | "custom" | "deepl";

export interface TranslationRecord {
  id: string;
  sourceText: string;
  translatedText: string;
  sourceLang: string;
  targetLang: string;
  engine: TranslationEngine;
  screenshotPath: string | null;
  ocrConfidence: number;
  timestamp: number;
  windowX: number | null;
  windowY: number | null;
  errorMessage: string | null;
}

// ========== 截图选区 ==========
export interface CaptureState {
  image: string; // 整个虚拟屏幕的 base64 jpeg（物理像素）
  virtualX: number;
  virtualY: number;
  virtualWidth: number;
  virtualHeight: number;
}

export interface SelectionRect {
  x: number; // 物理像素，虚拟屏幕坐标
  y: number;
  width: number;
  height: number;
}

// ========== 用户配置 ==========
export interface UserConfig {
  shortcutKey: string;
  defaultEngine: TranslationEngine;
  defaultSourceLang: string;
  defaultTargetLang: string;
  useArtisticFont: boolean;
  windowOpacity: number;
  dashboardAlwaysOnTop: boolean;
  resultWindowAlwaysOnTop: boolean;
  autoStart: boolean;
  ocrProvider: "local" | "cloud";
  dashboardPosition: { x: number; y: number } | null;
  dashboardSize: { width: number; height: number } | null;
  dashboardCollapsed: boolean;
  customAiBaseUrl: string;
  customAiApiKey: string;
  customAiModel: string;
}

export const DEFAULT_CONFIG: UserConfig = {
  shortcutKey: "Ctrl+Shift+A",
  defaultEngine: "google",
  defaultSourceLang: "auto",
  defaultTargetLang: "zh-CN",
  useArtisticFont: true,
  windowOpacity: 1,
  dashboardAlwaysOnTop: true,
  resultWindowAlwaysOnTop: false,
  autoStart: false,
  ocrProvider: "local",
  dashboardPosition: null,
  dashboardSize: null,
  dashboardCollapsed: false,
  customAiBaseUrl: "https://api.openai.com/v1",
  customAiApiKey: "",
  customAiModel: "gpt-4o-mini",
};

export const SOURCE_LANGS: { code: string; label: string }[] = [
  { code: "auto", label: "自动检测" },
  { code: "zh-CN", label: "中文" },
  { code: "en", label: "英语" },
  { code: "ja", label: "日语" },
  { code: "ko", label: "韩语" },
  { code: "fr", label: "法语" },
  { code: "de", label: "德语" },
  { code: "es", label: "西班牙语" },
  { code: "ru", label: "俄语" },
];

export const TARGET_LANGS: { code: string; label: string }[] = [
  { code: "zh-CN", label: "简体中文" },
  { code: "en", label: "English" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "fr", label: "Français" },
  { code: "de", label: "Deutsch" },
  { code: "es", label: "Español" },
  { code: "ru", label: "Русский" },
];
