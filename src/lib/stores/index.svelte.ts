// Minimal runes stores. Svelte 5 uses $state/$derived directly in components;
// this file holds app-level singletons only.

import type { Point } from "../overlay/lasso.ts";

export interface OcrWord {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Settings {
  hotkeyGesture: string;
  ignoreHotkeyInFullscreen: boolean;
  uiSounds: boolean;
  scanQrCodes: boolean;
  overlayZoom: boolean;
  maxLongSidePx: number;
  paddingPx: number;
  hideDelayMilliseconds: number;
  lassoMinDiagonalPx: number;
  ocrLanguageTag: string;
  textSearchEngineId: string;
  textSearchInBuiltInBrowser: boolean;
  browserDataCleanupDays: number;
  saveMusicHistory: boolean;
  musicHistoryRetentionDays: number;
  searchProviderId: string;
  hiddenSearchProviderIds: string[];
  appLanguageTag: string;
  targetLang: string;
  translationTargetLanguage: string;
  overlayPenEnabled: boolean;
  hotkeysPaused: boolean;
  useGoogleLensOcr: boolean;
  useSystemAccent: boolean;
  onboardingCompleted: boolean;
}

export const settings = $state<Settings>({
  hotkeyGesture: "Ctrl+Alt+Z",
  ignoreHotkeyInFullscreen: true,
  uiSounds: true,
  scanQrCodes: true,
  overlayZoom: true,
  maxLongSidePx: 1600,
  paddingPx: 8,
  hideDelayMilliseconds: 60,
  lassoMinDiagonalPx: 12,
  ocrLanguageTag: "",
  textSearchEngineId: "matchimagesearch",
  textSearchInBuiltInBrowser: false,
  browserDataCleanupDays: 28,
  saveMusicHistory: true,
  musicHistoryRetentionDays: 28,
  searchProviderId: "googlelens",
  hiddenSearchProviderIds: ["yandeximages"],
  targetLang: "pt-BR",
  translationTargetLanguage: "en",
  overlayPenEnabled: true,
  hotkeysPaused: false,
  useGoogleLensOcr: false,
  useSystemAccent: true,
  appLanguageTag: "",
  onboardingCompleted: false,
});

// Mutable overlay state during a drag session.
export interface OverlaySession {
  active: boolean;
  mode: "lasso" | "text" | "music" | "widget" | null;
  screenshotDataUrl: string | null;   // full-screen PNG/JPEG data URL
  screenshotNaturalSize: { w: number; h: number } | null;
  lassoPolygon: Point[] | null;
  selectionBounds: { x: number; y: number; width: number; height: number } | null;
  // Focused crop shown after the lasso completes, before choosing an action.
  croppedDataUrl: string | null;
  // OCR words for the selectable overlay (Text chip → Select words).
  ocrWords: OcrWord[];
}

export const overlaySession = $state<OverlaySession>({
  active: false,
  mode: null,
  screenshotDataUrl: null,
  screenshotNaturalSize: null,
  lassoPolygon: null,
  selectionBounds: null,
  croppedDataUrl: null,
  ocrWords: [],
});

export const musicState = $state({
  listening: false,
  lastResult: null as unknown | null,
  history: [] as unknown[],
});

export const toast = $state({ message: "", isError: false, visible: false });
let toastTimer: ReturnType<typeof setTimeout> | undefined;

export function showToast(message: string, isError = false) {
  toast.message = message;
  toast.isError = isError;
  toast.visible = true;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toast.visible = false), 3000);
}

export const DEFAULT_ACCENT_COLOR = "#4285f4";

export function accentCssValue(useSystemAccent: boolean): string {
  if (!useSystemAccent) return DEFAULT_ACCENT_COLOR;
  if (typeof CSS !== "undefined" && typeof CSS.supports === "function" && CSS.supports("color", "AccentColor")) {
    return "AccentColor";
  }
  return DEFAULT_ACCENT_COLOR;
}

export function resolveAccentColors(useSystemAccent: boolean): { stroke: string; fill: string } {
  const fallback = { stroke: DEFAULT_ACCENT_COLOR, fill: "rgba(66, 133, 244, 0.14)" };
  if (!useSystemAccent || typeof document === "undefined") return fallback;
  const cssVal = accentCssValue(true);
  if (cssVal === DEFAULT_ACCENT_COLOR) return fallback;

  const probe = document.createElement("span");
  probe.style.color = cssVal;
  probe.style.display = "none";
  document.body?.appendChild(probe);
  const computed = getComputedStyle(probe).color;
  probe.remove();

  const match = computed.match(/^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*([\d.]+))?\s*\)$/);
  if (!match) return fallback;
  const r = Number(match[1]);
  const g = Number(match[2]);
  const b = Number(match[3]);
  const a = match[4] !== undefined ? Number(match[4]) : 1;
  if (a === 0) return fallback;
  return {
    stroke: `rgb(${r}, ${g}, ${b})`,
    fill: `rgba(${r}, ${g}, ${b}, 0.14)`,
  };
}