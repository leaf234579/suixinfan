import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/inter";
import "@fontsource-variable/playfair-display";
import "@fontsource/noto-serif-sc/400.css";
import "@fontsource/noto-serif-sc/600.css";
import "./styles/theme.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "./lib/tauri";
import Dashboard from "./components/Dashboard";
import ResultWindow from "./components/ResultWindow";
import Settings from "./components/Settings";
import History from "./components/History";
import CaptureOverlay from "./components/CaptureOverlay";

function resolveLabel(): string {
  if (!isTauri()) return "dashboard";
  try {
    return getCurrentWindow().label;
  } catch {
    return "dashboard";
  }
}

const label = resolveLabel();

function App() {
  if (label === "capture-overlay") return <CaptureOverlay />;
  if (label.startsWith("result-")) {
    return <ResultWindow id={label.slice("result-".length)} />;
  }
  if (label === "settings") return <Settings />;
  if (label === "history") return <History />;
  return <Dashboard />;
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
