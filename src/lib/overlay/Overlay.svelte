<script lang="ts">
  import LassoOverlay from "$lib/overlay/LassoOverlay.svelte";
  import TextOverlay from "../../pages/TextOverlay.svelte";
  import Onboarding from "$lib/overlay/Onboarding.svelte";
  import CommandPalette from "$lib/overlay/CommandPalette.svelte";
  import LibraryDrawer from "$lib/overlay/LibraryDrawer.svelte";
  import { createFullScreenSelection, rectToPolygon, type Point } from "$lib/overlay/lasso.ts";
  import {
    composeBurnedInDataUrl,
    createArrowAnnotation,
    createOpaqueMaskAnnotation,
    createRectAnnotation,
    createStepMarkerAnnotation,
    hitTestAnnotations,
    moveAnnotation,
    nextStepNumber,
    renderAnnotations,
    resizeAnnotationHandle,
    type AnnotationHandle,
    type AnnotationKind,
    type VectorAnnotation,
  } from "$lib/overlay/annotations.ts";
  import {
    DEFAULT_QUICK_ACTIONS,
    DEFAULT_RECIPES,
    findRecipeByShortcut,
    normalizeShortcut,
    type CaptureRecipe,
    type CommandContext,
  } from "$lib/overlay/recipes.ts";
  import { textSearchEngines } from "$lib/search/text-search-engines.ts";
  import {
    a11yAnnouncement,
    accentCssValue,
    announceA11y,
    clearCompareFrames,
    compareFrame,
    DEFAULT_TOOLBAR_ORDER,
    overlaySession,
    recentFrames,
    resolveAccentColors,
    setCompareFrames,
    setRecentFrames,
    settings,
    showToast,
    toast,
    type OcrWord,
  } from "$lib/stores/index.svelte";
  import {
    backend,
    type CaptureDiagnostics,
    type DetectedCode,
    type ImageExportFormat,
    type LastRegion,
    type LoadedLibraryImage,
    type MonitorInfo,
    type OcrLanguageCatalog,
    type OcrPreprocessOptions,
    type OfflineTranslationStatus,
    type PdfPageInput,
    type PiiMatch,
    type SharingDisclosure,
    type TranslatedOverlayBlock,
    type TranslatedSegment,
    type TtsVoice,
  } from "$lib/ipc.ts";
  import { formatDimensions, t, tp } from "$lib/i18n.ts";
  import { listen } from "@tauri-apps/api/event";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount, tick } from "svelte";
  import { playSound } from "$lib/sound.ts";

  function withTimeout<T>(p: Promise<T>, ms: number, label: string): Promise<T> {
    return Promise.race([
      p,
      new Promise<never>((_, rej) =>
        setTimeout(() => rej(new Error(`${label} timed out (${ms / 1000}s)`)), ms)
      ),
    ]) as Promise<T>;
  }

  type DrawerPanel =
    | null
    | "annotate"
    | "ocr"
    | "translate"
    | "search"
    | "qr"
    | "export"
    | "frames";

  let isVisible = $state(false);
  let mode = $state<"lasso" | "crop" | "text" | null>(null);
  let detectedKind = $state<"image" | "text" | "qr">("image");
  let activePanel = $state<DrawerPanel>(null);

  let searchProvider = $state(settings.searchProviderId);
  let searchMenuOpen = $state(false);
  let textMenuOpen = $state(false);
  let translateMenuOpen = $state(false);
  let monitorMenuOpen = $state(false);

  let translationResult = $state<string | null>(null);
  let askAiOpen = $state(false);
  let askAiQuery = $state("");
  let askAiBusy = $state(false);
  let aiResult = $state<string | null>(null);
  let askAiInput: HTMLInputElement | undefined = $state();
  let selectedOcrWord = $state<string | null>(null);

  // Capture helpers & diagnostics
  let delayedCountdown = $state<number | null>(null);
  let lastRegion = $state<LastRegion | null>(null);
  let monitors = $state<MonitorInfo[]>([]);
  let diagnostics = $state<CaptureDiagnostics | null>(null);
  let showDiagnostics = $state(false);
  let recurringTimerActive = $state(false);
  let recurringIntervalSec = $state(5);
  let recurringCount = $state(0);
  let recurringTimerHandle: ReturnType<typeof setInterval> | null = null;
  let importInputEl: HTMLInputElement | undefined = $state();

  // Command palette & Library drawer
  let commandPaletteOpen = $state(false);
  let libraryDrawerOpen = $state(false);

  // Crop editing, annotations, PII, before/after & perspective warp
  let originalCroppedDataUrl = $state<string | null>(null);
  let annotations = $state<VectorAnnotation[]>([]);
  let selectedAnnotationId = $state<string | null>(null);
  let activeTool = $state<"select" | AnnotationKind>("select");
  let annotationColor = $state("#e53935");
  let maskColor = $state("#0b0d10");
  let piiMatches = $state<PiiMatch[]>([]);
  let reviewBeforeSend = $state(true);
  let pendingReviewAction = $state<{
    label: string;
    previewUrl: string;
    onConfirm: () => Promise<void>;
  } | null>(null);
  let compareOriginalMode = $state(false);
  let compareSplitPct = $state(50);
  let compareOriginalBurnedUrl = $state<string | null>(null);

  let cropPreviewImg: HTMLImageElement | undefined = $state();
  let annotationCanvas: HTMLCanvasElement | undefined = $state();
  let cropFrame = $state({ naturalW: 0, naturalH: 0, renderW: 0, renderH: 0 });
  let annDragMode = $state<
    | null
    | { type: "create"; kind: AnnotationKind; start: Point }
    | { type: "move"; id: string; last: Point }
    | { type: "resize"; id: string; handle: AnnotationHandle }
  >(null);

  let warpActive = $state(false);
  let warpCorners = $state<[Point, Point, Point, Point]>([
    { x: 0, y: 0 },
    { x: 100, y: 0 },
    { x: 100, y: 100 },
    { x: 0, y: 100 },
  ]);
  let draggingWarpCorner = $state<number | null>(null);

  // Export options
  let exportFormat = $state<ImageExportFormat>("png");
  let exportQuality = $state(90);
  let exportCounter = $state(1);
  let pdfPageSize = $state<"a4" | "letter" | "fit">("a4");
  let pdfMarginPt = $state(24);
  let multipageQueue = $state<PdfPageInput[]>([]);
  let markdownDestDir = $state(settings.namedFolders[0]?.path || settings.libraryPath || "");
  let markdownTitle = $state("capture-note");
  let saveCollectionName = $state("");

  // OCR panel options
  let ocrLanguages = $state<OcrLanguageCatalog>({
    installed: ["eng"],
    search_dirs: [],
    install_guidance: "",
  });
  let captureOcrLang = $state(settings.ocrLanguageTag || "eng");
  let preprocessEnabled = $state(false);
  let manualThreshold = $state(128);
  let preprocessOpts = $state<OcrPreprocessOptions>({
    contrast: 1.25,
    threshold: null,
    auto_otsu: true,
    invert: false,
    deskew: true,
  });
  let lastSkewDeg = $state<number | null>(null);
  let tablePreview = $state<string | null>(null);
  let showReadingOrder = $state(false);

  // Translation & TTS
  const translationLanguages = [
    { code: "en", name: "English (en)" },
    { code: "pt", name: "Portuguese (pt)" },
    { code: "es", name: "Spanish (es)" },
    { code: "fr", name: "French (fr)" },
    { code: "de", name: "German (de)" },
    { code: "ja", name: "Japanese (ja)" },
    { code: "ko", name: "Korean (ko)" },
    { code: "zh", name: "Chinese (zh)" },
    { code: "it", name: "Italian (it)" },
    { code: "ru", name: "Russian (ru)" },
  ];
  let sourceLang = $state("");
  let targetLang = $state(
    settings.translationTargetLanguage === ""
      ? ""
      : settings.translationTargetLanguage || settings.targetLang || "en"
  );
  let bilingualSegments = $state<TranslatedSegment[]>([]);
  let offlineStatus = $state<OfflineTranslationStatus | null>(null);
  let overlayBlocks = $state<TranslatedOverlayBlock[]>([]);
  let showOverlayBlocks = $state(false);
  let ttsSpeaking = $state(false);
  let ttsVoices = $state<TtsVoice[]>([]);
  let selectedVoiceLang = $state("");

  // Search & Privacy
  let editableSearchQuery = $state("");
  let domainFilter = $state("");
  let exactPhrase = $state(false);
  let multiEngineIds = $state<string[]>(["google", "duckduckgo"]);
  let multiPreviewUrls = $state<string[]>([]);
  let confirmMultiPending = $state(false);
  let visualSearchContext = $state("");
  let sharingDisclosure = $state<SharingDisclosure | null>(null);
  let pendingVisualConfirm = $state<{ providerId: string; b64: string } | null>(null);

  // QR & Barcodes
  let detectedCodes = $state<DetectedCode[]>([]);
  let qrGenInput = $state("");
  let qrGenImageUrl = $state<string | null>(null);

  let pendingPostCropAction = $state<null | "ocr-selection" | "scan-qr">(null);
  let pendingRecipeAfterCapture = $state<CaptureRecipe | null>(null);

  let unlistenToggle: UnlistenFn | null = null;
  let unlistenFrame: UnlistenFn | null = null;
  let unlistenHotkey: UnlistenFn | null = null;
  let dbusUnlisteners: UnlistenFn[] = [];

  let accentCss = $derived(accentCssValue(settings.useSystemAccent));
  let accentColors = $derived(resolveAccentColors(settings.useSystemAccent));
  let uiScale = $derived(Math.max(0.85, Math.min(1.5, settings.uiScale || 1)));

  const orderedToolbarItems = $derived(
    settings.toolbarOrder && settings.toolbarOrder.length > 0
      ? settings.toolbarOrder
      : [...DEFAULT_TOOLBAR_ORDER]
  );

  const ocrFullText = $derived(
    (overlaySession.ocrWords ?? []).map((w) => w.text).join(" ").trim()
  );

  const allSearchEngines = $derived([
    ...textSearchEngines.map((e) => ({ id: e.id, name: e.name })),
    ...(settings.customSearchEngines ?? []).map((e) => ({
      id: e.id,
      name: `${e.name} (${t("search.customEngine")})`,
    })),
  ]);

  const commandContext = $derived<CommandContext>({
    windowKind: "overlay",
    hasSelection: Boolean(overlaySession.selectionBounds),
    hasImage: Boolean(overlaySession.croppedDataUrl),
    hasOcrText: Boolean(ocrFullText),
    profileId: settings.activeProfile || "default",
    runAction: (id, payload) => executeCommandAction(id, payload),
  });

  $effect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.style.setProperty("--zf-accent", accentCss);
    }
  });

  $effect(() => {
    if (ocrFullText && !editableSearchQuery) {
      editableSearchQuery = ocrFullText;
    }
  });

  $effect(() => {
    if (
      (annotations.length > 0 || overlayBlocks.length > 0) &&
      compareOriginalMode &&
      overlaySession.croppedDataUrl
    ) {
      void getBurnedInDataUrl("png", 100)
        .then((u) => {
          if (u) compareOriginalBurnedUrl = u;
        })
        .catch(() => {});
    } else {
      compareOriginalBurnedUrl = overlaySession.croppedDataUrl;
    }
  });

  $effect(() => {
    void annotations;
    void selectedAnnotationId;
    void warpActive;
    void warpCorners;
    void cropFrame;
    drawAnnotationOverlay();
  });

  async function refreshSettings() {
    try {
      const data = await backend.getSettings();
      Object.assign(settings, data);
      searchProvider = settings.searchProviderId;
      captureOcrLang = settings.ocrLanguageTag || "eng";
      targetLang =
        settings.translationTargetLanguage === ""
          ? ""
          : settings.translationTargetLanguage || settings.targetLang || "en";
      if (!markdownDestDir) {
        markdownDestDir = settings.namedFolders[0]?.path || settings.libraryPath || "";
      }
    } catch {
      // Keep current in-memory defaults
    }
  }

  async function loadCaptureMetadata() {
    try {
      const [diag, lastReg, monList, frames] = await Promise.all([
        backend.getCaptureDiagnostics().catch(() => null),
        backend.getLastRegion().catch(() => null),
        backend.listMonitors().catch(() => []),
        backend.getRecentFrames().catch(() => []),
      ]);
      diagnostics = diag;
      lastRegion = lastReg;
      monitors = monList;
      setRecentFrames(frames);
    } catch {
      // Non-fatal metadata load
    }
  }

  function resetCropWorkspaceState() {
    activePanel = null;
    searchMenuOpen = false;
    textMenuOpen = false;
    translateMenuOpen = false;
    monitorMenuOpen = false;
    translationResult = null;
    askAiOpen = false;
    askAiQuery = "";
    askAiBusy = false;
    aiResult = null;
    selectedOcrWord = null;
    annotations = [];
    selectedAnnotationId = null;
    activeTool = "select";
    piiMatches = [];
    pendingReviewAction = null;
    compareOriginalMode = false;
    warpActive = false;
    tablePreview = null;
    showReadingOrder = false;
    bilingualSegments = [];
    overlayBlocks = [];
    showOverlayBlocks = false;
    detectedCodes = [];
    qrGenImageUrl = null;
    editableSearchQuery = "";
    confirmMultiPending = false;
    multiPreviewUrls = [];
    pendingVisualConfirm = null;
    lastSkewDeg = null;
  }

  function resetOverlayState() {
    mode = null;
    detectedKind = "image";
    resetCropWorkspaceState();
    originalCroppedDataUrl = null;
    overlaySession.ocrWords = [];
    overlaySession.croppedDataUrl = null;
    overlaySession.selectionBounds = null;
    overlaySession.lassoPolygon = null;
  }

  function stopRecurringTimer() {
    if (recurringTimerHandle !== null) {
      clearInterval(recurringTimerHandle);
      recurringTimerHandle = null;
    }
    recurringTimerActive = false;
  }

  function startRecurringTimer() {
    stopRecurringTimer();
    recurringTimerActive = true;
    recurringCount = 0;
    recurringTimerHandle = setInterval(() => {
      void (async () => {
        try {
          const dataUrl = await backend.grabFrame(false);
          recurringCount += 1;
          overlaySession.screenshotDataUrl = dataUrl;
          void loadCaptureMetadata();
        } catch (e) {
          showToast(String(e), true);
          stopRecurringTimer();
        }
      })();
    }, Math.max(1, recurringIntervalSec) * 1000);
  }

  function shortcutFromEvent(e: KeyboardEvent): string {
    const parts: string[] = [];
    if (e.ctrlKey || e.metaKey) parts.push("Ctrl");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (!["Control", "Shift", "Alt", "Meta"].includes(e.key)) {
      parts.push(e.key.length === 1 ? e.key.toUpperCase() : e.key);
    }
    return parts.join("+");
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!isVisible) return;

    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      e.stopPropagation();
      commandPaletteOpen = !commandPaletteOpen;
      return;
    }

    const tag = (e.target as HTMLElement | null)?.tagName;
    const isTyping = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";

    if (!isTyping && !commandPaletteOpen && !libraryDrawerOpen) {
      const gesture = shortcutFromEvent(e);
      const normalizedGesture = normalizeShortcut(gesture);
      if (normalizedGesture) {
        const quickActions =
          settings.quickActions.length > 0 ? settings.quickActions : DEFAULT_QUICK_ACTIONS;
        const hasTextSelection = Boolean(window.getSelection()?.toString());
        const matchedQa = quickActions.find(
          (qa) =>
            qa.enabled !== false &&
            normalizeShortcut(qa.shortcut) === normalizedGesture &&
            !(hasTextSelection && (qa.action === "copy_image" || qa.action === "edit.copyImage"))
        );
        if (matchedQa) {
          e.preventDefault();
          void executeQuickAction(matchedQa.action);
          return;
        }
      }
      const recipes = settings.recipes.length > 0 ? settings.recipes : DEFAULT_RECIPES;
      const matchedRecipe = findRecipeByShortcut(
        recipes,
        gesture,
        settings.activeProfile || "default"
      );
      if (matchedRecipe) {
        e.preventDefault();
        void executeRecipe(matchedRecipe);
        return;
      }
    }

    if (mode === "crop" && !isTyping && (e.key === "Delete" || e.key === "Backspace") && selectedAnnotationId) {
      e.preventDefault();
      annotations = annotations.filter((a) => a.id !== selectedAnnotationId);
      selectedAnnotationId = null;
      return;
    }

    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "a") {
      if (isTyping || mode !== null) return;
      e.preventDefault();
      const { bounds, path } = createFullScreenSelection(window.innerWidth, window.innerHeight);
      playSound("selection_done");
      void onComplete(bounds, path);
      return;
    }

    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "r") {
      if (isTyping || mode !== null) return;
      e.preventDefault();
      void onRepeatLastRegion();
      return;
    }

    if (e.key !== "Escape") return;
    if (commandPaletteOpen) {
      e.stopPropagation();
      commandPaletteOpen = false;
    } else if (libraryDrawerOpen) {
      e.stopPropagation();
      libraryDrawerOpen = false;
    } else if (pendingReviewAction) {
      e.stopPropagation();
      pendingReviewAction = null;
    } else if (compareFrame.active) {
      e.stopPropagation();
      clearCompareFrames();
    } else if (aiResult) {
      e.stopPropagation();
      aiResult = null;
    } else if (askAiOpen) {
      e.stopPropagation();
      askAiOpen = false;
    } else if (translationResult) {
      e.stopPropagation();
      translationResult = null;
    } else if (activePanel) {
      e.stopPropagation();
      activePanel = null;
    } else {
      stopRecurringTimer();
      void backend.closeOverlay();
    }
  }

  function handleDocumentClick(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (!target?.closest(".search-dropdown")) {
      searchMenuOpen = false;
      textMenuOpen = false;
      translateMenuOpen = false;
      monitorMenuOpen = false;
    }
  }

  function handlePaste(e: ClipboardEvent) {
    if (!isVisible) return;
    const items = e.clipboardData?.items;
    if (!items) return;
    for (const item of items) {
      if (item.type.startsWith("image/")) {
        const file = item.getAsFile();
        if (file) {
          e.preventDefault();
          loadImageFile(file);
          return;
        }
      }
    }
  }

  function loadImageFile(file: File) {
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = typeof reader.result === "string" ? reader.result : null;
      if (!dataUrl) return;
      loadDataUrlIntoCrop(dataUrl);
      showToast(file.name || t("recipes.importImage"));
    };
    reader.readAsDataURL(file);
  }

  function loadDataUrlIntoCrop(dataUrl: string) {
    resetCropWorkspaceState();
    overlaySession.ocrWords = [];
    overlaySession.croppedDataUrl = dataUrl;
    originalCroppedDataUrl = dataUrl;
    detectedKind = "image";
    mode = "crop";
    const b64 = dataUrl.split(",")[1];
    if (b64) void detectCropContent(b64);
  }

  async function pasteFromClipboardButton() {
    try {
      if (navigator.clipboard && "read" in navigator.clipboard) {
        const clipItems = await navigator.clipboard.read();
        for (const item of clipItems) {
          const imgType = item.types.find((tpName) => tpName.startsWith("image/"));
          if (imgType) {
            const blob = await item.getType(imgType);
            const reader = new FileReader();
            reader.onload = () => {
              if (typeof reader.result === "string") loadDataUrlIntoCrop(reader.result);
            };
            reader.readAsDataURL(blob);
            return;
          }
        }
      }
      showToast(t("recipes.pasteClipboard"), true);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  function handleToggle(e: { payload: string }) {
    const dataUrl = e.payload;
    void backend.debugLog(`toggle-overlay len=${dataUrl?.length ?? 0}`);
    isVisible = !!dataUrl;
    resetOverlayState();
    if (!dataUrl) {
      pendingPostCropAction = null;
      pendingRecipeAfterCapture = null;
      stopRecurringTimer();
      overlaySession.screenshotDataUrl = null;
      return;
    }
    void refreshSettings();
    void loadCaptureMetadata();
    playSound("overlay_opened");
    overlaySession.screenshotDataUrl = dataUrl;
    setTimeout(async () => {
      if (overlaySession.screenshotDataUrl) return;
      try {
        const pending = await invoke<string | null>("get_pending_frame");
        if (pending) overlaySession.screenshotDataUrl = pending;
      } catch {
        // Ignore if overlay closed
      }
    }, 300);
  }

  async function triggerDbusCaptureRegion() {
    if (!isVisible) {
      await backend.startOverlay();
      return;
    }
    resetOverlayState();
    if (!overlaySession.screenshotDataUrl) {
      try {
        overlaySession.screenshotDataUrl = await backend.grabFrame(false);
      } catch (e) {
        showToast(`${t("common.error")}: ${e}`, true);
      }
    }
  }

  onMount(() => {
    let disposed = false;
    void (async () => {
      void backend.debugLog("Overlay mounted");
      await refreshSettings();
      void loadCaptureMetadata();
      try {
        const win = getCurrentWindow();
        const visible = await win.isVisible();
        if (visible) {
          const pending = await invoke<string | null>("get_pending_frame");
          if (pending) {
            resetOverlayState();
            isVisible = true;
            overlaySession.screenshotDataUrl = pending;
          }
        }
      } catch (e) {
        console.error("[zf] recovery failed", e);
      }
      unlistenFrame = await listen<string>("zeroflow://overlay-frame", (e) => {
        overlaySession.screenshotDataUrl = e.payload;
      });
      unlistenHotkey = await listen("zeroflow://hotkey", () => {
        stopRecurringTimer();
        void backend.closeOverlay();
      });
      dbusUnlisteners = await Promise.all([
        listen("zeroflow://dbus-toggle-overlay", () => {
          if (isVisible) {
            stopRecurringTimer();
            void backend.closeOverlay();
          } else {
            void backend.startOverlay();
          }
        }),
        listen("zeroflow://dbus-capture-region", () => {
          pendingPostCropAction = null;
          void triggerDbusCaptureRegion();
        }),
        listen("zeroflow://dbus-ocr-selection", () => {
          if (isVisible && overlaySession.croppedDataUrl) {
            void onOcrSelect();
          } else {
            pendingPostCropAction = "ocr-selection";
            void triggerDbusCaptureRegion();
          }
        }),
        listen("zeroflow://dbus-scan-qr", () => {
          if (isVisible && overlaySession.croppedDataUrl) {
            void onScanQr();
          } else {
            pendingPostCropAction = "scan-qr";
            void triggerDbusCaptureRegion();
          }
        }),
      ]);
      if (disposed) {
        for (const unlisten of dbusUnlisteners) unlisten();
        dbusUnlisteners = [];
      }
      window.addEventListener("keydown", handleKeydown);
      window.addEventListener("click", handleDocumentClick);
      window.addEventListener("paste", handlePaste);
      unlistenToggle = await listen<string>("zeroflow://toggle-overlay", handleToggle);
    })();

    return () => {
      disposed = true;
      stopRecurringTimer();
      if (unlistenToggle) unlistenToggle();
      if (unlistenFrame) unlistenFrame();
      if (unlistenHotkey) unlistenHotkey();
      for (const unlisten of dbusUnlisteners) unlisten();
      dbusUnlisteners = [];
      window.removeEventListener("keydown", handleKeydown);
      window.removeEventListener("click", handleDocumentClick);
      window.removeEventListener("paste", handlePaste);
    };
  });

  async function onComplete(
    bounds: { x: number; y: number; width: number; height: number },
    path: { x: number; y: number }[]
  ) {
    resetCropWorkspaceState();
    overlaySession.ocrWords = [];
    overlaySession.croppedDataUrl = null;
    overlaySession.lassoPolygon = path;
    overlaySession.selectionBounds = bounds;
    void backend.setLastRegion(bounds).catch(() => {});
    lastRegion = bounds;

    let jpeg: string;
    try {
      jpeg = await backend.cropSelection(path);
    } catch (e) {
      showToast(`Crop failed: ${e}`, true);
      return;
    }
    const url = `data:image/jpeg;base64,${jpeg}`;
    overlaySession.croppedDataUrl = url;
    originalCroppedDataUrl = url;
    detectedKind = "image";
    mode = "crop";
    if (pendingRecipeAfterCapture) {
      const nextRecipe = pendingRecipeAfterCapture;
      pendingRecipeAfterCapture = null;
      void executeRecipe(nextRecipe);
      return;
    }
    if (pendingPostCropAction === "ocr-selection") {
      pendingPostCropAction = null;
      void onOcrSelect();
      return;
    }
    if (pendingPostCropAction === "scan-qr") {
      pendingPostCropAction = null;
      void onScanQr();
      return;
    }
    void detectCropContent(jpeg);
  }

  async function onDelayedCapture(delaySec = 3) {
    playSound("tap");
    delayedCountdown = delaySec;
    const interval = setInterval(() => {
      if (delayedCountdown !== null && delayedCountdown > 1) {
        delayedCountdown -= 1;
      } else {
        clearInterval(interval);
      }
    }, 1000);
    try {
      const dataUrl = await backend.grabFrameDelayed(delaySec * 1000, false);
      clearInterval(interval);
      delayedCountdown = null;
      resetOverlayState();
      overlaySession.screenshotDataUrl = dataUrl;
      void loadCaptureMetadata();
    } catch (e) {
      clearInterval(interval);
      delayedCountdown = null;
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onRepeatLastRegion() {
    playSound("tap");
    try {
      const jpeg = await backend.cropLastRegion();
      loadDataUrlIntoCrop(`data:image/jpeg;base64,${jpeg}`);
    } catch (e) {
      showToast(`${t("capture.repeatRegion")}: ${e}`, true);
    }
  }

  async function onCaptureWindow() {
    playSound("tap");
    try {
      const dataUrl = await backend.grabWindowPortal();
      loadDataUrlIntoCrop(dataUrl);
    } catch (e) {
      showToast(`${t("capture.window")}: ${e}`, true);
    }
  }

  async function onCaptureMonitor(m: MonitorInfo) {
    monitorMenuOpen = false;
    playSound("tap");
    const poly = rectToPolygon({ x: m.x, y: m.y, width: m.width, height: m.height });
    await onComplete({ x: m.x, y: m.y, width: m.width, height: m.height }, poly);
  }

  async function onReconnectBackend() {
    try {
      diagnostics = await backend.reconnectCaptureBackend();
      showToast(
        t("capture.portalBackend", {
          backend: diagnostics.backend,
          session: diagnostics.session_type,
        })
      );
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function detectCropContent(jpeg: string) {
    const targetUrl = `data:image/jpeg;base64,${jpeg}`;
    try {
      const [codes, ocrResult] = await Promise.all([
        settings.scanQrCodes ? backend.scanAllCodes(jpeg).catch(() => []) : Promise.resolve([]),
        backend.ocr(jpeg, captureOcrLang || "eng").catch(() => null),
      ]);
      if (overlaySession.croppedDataUrl !== targetUrl) return;
      if (codes.length > 0) {
        detectedCodes = codes;
        detectedKind = "qr";
        return;
      }
      const words = ocrResult?.words ?? [];
      if (words.length > 0) {
        overlaySession.ocrWords = words;
        editableSearchQuery = words.map((w) => w.text).join(" ").trim();
        const totalChars = words.reduce((acc, w) => acc + w.text.trim().length, 0);
        if (words.length >= 3 || totalChars >= 15) {
          detectedKind = "text";
        }
      }
    } catch {
      // Keep default "image"
    }
  }

  function wrapTextLines(
    ctx: CanvasRenderingContext2D,
    text: string,
    maxWidth: number
  ): string[] {
    const paragraphs = text.split(/\r?\n/);
    const lines: string[] = [];
    for (const para of paragraphs) {
      const words = para.trim().split(/\s+/).filter(Boolean);
      if (words.length === 0) {
        lines.push("");
        continue;
      }
      let current = words[0]!;
      for (let i = 1; i < words.length; i++) {
        const candidate = `${current} ${words[i]}`;
        if (ctx.measureText(candidate).width <= maxWidth) {
          current = candidate;
        } else {
          lines.push(current);
          current = words[i]!;
        }
      }
      lines.push(current);
    }
    return lines;
  }

  async function drawOverlayBlocksOnDataUrl(
    baseUrl: string,
    mime: string,
    quality: number
  ): Promise<string> {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () => reject(new Error("Failed to load image for overlay blocks burn-in"));
      el.src = baseUrl;
    });
    const w = Math.max(1, img.naturalWidth || img.width);
    const h = Math.max(1, img.naturalHeight || img.height);
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Failed to acquire 2D context for overlay blocks");
    ctx.drawImage(img, 0, 0, w, h);

    for (const blk of overlayBlocks) {
      const txt = blk.translated_text?.trim();
      if (!txt) continue;
      const bx = Math.max(0, Math.min(w - 1, blk.x));
      const by = Math.max(0, Math.min(h - 1, blk.y));
      const bw = Math.max(24, Math.min(w - bx, blk.width));
      const bh = Math.max(18, Math.min(h - by, blk.height));
      const pad = 4;

      ctx.save();
      ctx.fillStyle = "rgba(16, 18, 24, 0.9)";
      ctx.fillRect(bx, by, bw, bh);
      ctx.strokeStyle = "rgba(255, 255, 255, 0.35)";
      ctx.lineWidth = 1;
      ctx.strokeRect(bx, by, bw, bh);

      ctx.beginPath();
      ctx.rect(bx + 1, by + 1, Math.max(1, bw - 2), Math.max(1, bh - 2));
      ctx.clip();

      const fontSize = Math.max(11, Math.min(18, Math.floor((bh - pad * 2) * 0.72)));
      const lineHeight = Math.round(fontSize * 1.25);
      ctx.font = `600 ${fontSize}px system-ui, -apple-system, sans-serif`;
      ctx.fillStyle = "#ffffff";
      ctx.textBaseline = "top";
      ctx.textAlign = "left";

      const lines = wrapTextLines(ctx, txt, Math.max(12, bw - pad * 2));
      lines.forEach((line, idx) => {
        const ty = by + pad + idx * lineHeight;
        if (ty < by + bh) {
          ctx.fillText(line, bx + pad, ty);
        }
      });
      ctx.restore();
    }

    return canvas.toDataURL(mime, quality);
  }

  async function getBurnedInDataUrl(
    format: ImageExportFormat = "png",
    quality = 92
  ): Promise<string | null> {
    const src = overlaySession.croppedDataUrl;
    if (!src) return null;
    if (annotations.length === 0 && overlayBlocks.length === 0) return src;
    const mime =
      format === "jpeg" ? "image/jpeg" : format === "webp" ? "image/webp" : "image/png";
    if (overlayBlocks.length === 0) {
      return composeBurnedInDataUrl(src, annotations, {
        format: mime,
        quality: quality / 100,
      });
    }
    const baseUrl =
      annotations.length > 0
        ? await composeBurnedInDataUrl(src, annotations, { format: "image/png" })
        : src;
    return drawOverlayBlocksOnDataUrl(baseUrl, mime, quality / 100);
  }

  async function getBurnedInBase64(
    format: ImageExportFormat = "png",
    quality = 92
  ): Promise<string | null> {
    const url = await getBurnedInDataUrl(format, quality);
    return url ? url.split(",")[1] ?? null : null;
  }

  function hasOpaqueMasks(): boolean {
    return annotations.some((a) => a.kind === "opaqueMask");
  }

  async function runWithOptionalReview(label: string, action: (burnedB64: string) => Promise<void>) {
    const burnedUrl = await getBurnedInDataUrl(exportFormat, exportQuality);
    const burnedB64 = burnedUrl?.split(",")[1];
    if (!burnedUrl || !burnedB64) return;
    if (reviewBeforeSend && hasOpaqueMasks()) {
      pendingReviewAction = {
        label,
        previewUrl: burnedUrl,
        onConfirm: async () => {
          pendingReviewAction = null;
          await action(burnedB64);
        },
      };
      return;
    }
    await action(burnedB64);
  }

  function measureCropPreview() {
    if (!cropPreviewImg) return;
    cropFrame = {
      naturalW: cropPreviewImg.naturalWidth,
      naturalH: cropPreviewImg.naturalHeight,
      renderW: cropPreviewImg.clientWidth,
      renderH: cropPreviewImg.clientHeight,
    };
    if (annotationCanvas) {
      annotationCanvas.width = Math.max(1, cropFrame.renderW);
      annotationCanvas.height = Math.max(1, cropFrame.renderH);
    }
    if (warpActive && cropFrame.naturalW > 0) {
      warpCorners = [
        { x: 0, y: 0 },
        { x: cropFrame.naturalW, y: 0 },
        { x: cropFrame.naturalW, y: cropFrame.naturalH },
        { x: 0, y: cropFrame.naturalH },
      ];
    }
    drawAnnotationOverlay();
  }

  function toNaturalPoint(e: PointerEvent): Point {
    if (!annotationCanvas || cropFrame.renderW <= 0 || cropFrame.renderH <= 0) {
      return { x: 0, y: 0 };
    }
    const r = annotationCanvas.getBoundingClientRect();
    const sx = cropFrame.naturalW / cropFrame.renderW;
    const sy = cropFrame.naturalH / cropFrame.renderH;
    return {
      x: Math.max(0, Math.min(cropFrame.naturalW, (e.clientX - r.left) * sx)),
      y: Math.max(0, Math.min(cropFrame.naturalH, (e.clientY - r.top) * sy)),
    };
  }

  function drawAnnotationOverlay() {
    if (!annotationCanvas) return;
    const ctx = annotationCanvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, annotationCanvas.width, annotationCanvas.height);
    if (cropFrame.naturalW <= 0 || cropFrame.naturalH <= 0) return;

    const sx = cropFrame.renderW / cropFrame.naturalW;
    const sy = cropFrame.renderH / cropFrame.naturalH;

    renderAnnotations(ctx, annotations, {
      selectedId: selectedAnnotationId,
      showSelectionHandles: activePanel === "annotate",
      scaleX: sx,
      scaleY: sy,
    });

    if (warpActive) {
      ctx.save();
      ctx.strokeStyle = "#22d3ee";
      ctx.lineWidth = 2;
      ctx.beginPath();
      warpCorners.forEach((c, idx) => {
        const px = c.x * sx;
        const py = c.y * sy;
        if (idx === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      });
      ctx.closePath();
      ctx.stroke();
      for (const c of warpCorners) {
        ctx.fillStyle = "#ffffff";
        ctx.strokeStyle = "#0891b2";
        ctx.beginPath();
        ctx.arc(c.x * sx, c.y * sy, 7, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
      ctx.restore();
    }
  }

  function onAnnotationPointerDown(e: PointerEvent) {
    if (activePanel !== "annotate" || e.button !== 0 || !annotationCanvas) return;
    e.stopPropagation();
    const pt = toNaturalPoint(e);
    annotationCanvas.setPointerCapture(e.pointerId);

    if (warpActive) {
      const tol = 18 * (cropFrame.naturalW / Math.max(1, cropFrame.renderW));
      const idx = warpCorners.findIndex(
        (c) => Math.hypot(c.x - pt.x, c.y - pt.y) <= tol
      );
      if (idx !== -1) {
        draggingWarpCorner = idx;
      }
      return;
    }

    if (activeTool === "select") {
      const tol = 10 * (cropFrame.naturalW / Math.max(1, cropFrame.renderW));
      const hit = hitTestAnnotations(annotations, pt, tol);
      if (hit) {
        selectedAnnotationId = hit.id;
        annDragMode =
          hit.handle === "body"
            ? { type: "move", id: hit.id, last: pt }
            : { type: "resize", id: hit.id, handle: hit.handle };
      } else {
        selectedAnnotationId = null;
      }
      return;
    }

    if (activeTool === "stepMarker") {
      const stepNum = nextStepNumber(annotations);
      const marker = createStepMarkerAnnotation(pt, stepNum, { color: annotationColor });
      annotations = [...annotations, marker];
      selectedAnnotationId = marker.id;
      return;
    }

    annDragMode = { type: "create", kind: activeTool, start: pt };
    if (activeTool === "arrow") {
      const a = createArrowAnnotation(pt, pt, { color: annotationColor });
      annotations = [...annotations, a];
      selectedAnnotationId = a.id;
    } else if (activeTool === "rect") {
      const r = createRectAnnotation(
        { x: pt.x, y: pt.y, width: 1, height: 1 },
        { color: annotationColor }
      );
      annotations = [...annotations, r];
      selectedAnnotationId = r.id;
    } else if (activeTool === "opaqueMask") {
      const m = createOpaqueMaskAnnotation(
        { x: pt.x, y: pt.y, width: 1, height: 1 },
        { fillColor: maskColor }
      );
      annotations = [...annotations, m];
      selectedAnnotationId = m.id;
    }
  }

  function onAnnotationPointerMove(e: PointerEvent) {
    if (!annotationCanvas) return;
    const pt = toNaturalPoint(e);
    if (warpActive && draggingWarpCorner !== null) {
      warpCorners = warpCorners.map((c, i) => (i === draggingWarpCorner ? pt : c)) as [
        Point,
        Point,
        Point,
        Point,
      ];
      return;
    }
    if (!annDragMode) return;
    const bounds = { width: cropFrame.naturalW, height: cropFrame.naturalH };
    if (annDragMode.type === "move") {
      const targetId = annDragMode.id;
      const dx = pt.x - annDragMode.last.x;
      const dy = pt.y - annDragMode.last.y;
      annDragMode.last = pt;
      annotations = annotations.map((a) =>
        a.id === targetId ? moveAnnotation(a, dx, dy, bounds) : a
      );
      return;
    }
    if (annDragMode.type === "resize") {
      const targetId = annDragMode.id;
      const handle = annDragMode.handle;
      annotations = annotations.map((a) =>
        a.id === targetId ? resizeAnnotationHandle(a, handle, pt, bounds) : a
      );
      return;
    }
    if (annDragMode.type === "create" && selectedAnnotationId) {
      const s = annDragMode.start;
      annotations = annotations.map((a) => {
        if (a.id !== selectedAnnotationId) return a;
        if (a.kind === "arrow") return { ...a, end: pt };
        if (a.kind === "rect" || a.kind === "opaqueMask") {
          return {
            ...a,
            x: Math.min(s.x, pt.x),
            y: Math.min(s.y, pt.y),
            width: Math.max(4, Math.abs(pt.x - s.x)),
            height: Math.max(4, Math.abs(pt.y - s.y)),
          };
        }
        return a;
      });
    }
  }

  function onAnnotationPointerUp(e: PointerEvent) {
    annotationCanvas?.releasePointerCapture?.(e.pointerId);
    draggingWarpCorner = null;
    annDragMode = null;
  }

  async function onDetectPii() {
    playSound("tap");
    let words = overlaySession.ocrWords;
    if (words.length === 0) {
      const b64 = overlaySession.croppedDataUrl?.split(",")[1];
      if (!b64) return;
      try {
        const doc = await backend.ocr(b64, captureOcrLang || "eng");
        words = doc.words;
        overlaySession.ocrWords = words;
      } catch (e) {
        showToast(`OCR failed: ${e}`, true);
        return;
      }
    }
    const text = words.map((w) => w.text).join(" ");
    if (!text.trim()) {
      showToast(tp("edit.piiFoundOne", "edit.piiFoundMany", 0));
      return;
    }
    try {
      const matches = await backend.detectPiiPatterns(text);
      piiMatches = matches;
      showToast(tp("edit.piiFoundOne", "edit.piiFoundMany", matches.length));
      if (matches.length > 0) {
        activePanel = "annotate";
      }
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  function maskRectForPiiMatch(match: PiiMatch) {
    const words = overlaySession.ocrWords;
    let cursor = 0;
    const hitWords: OcrWord[] = [];
    for (const w of words) {
      const start = cursor;
      const end = start + w.text.length;
      if (end > match.start && start < match.end) {
        hitWords.push(w);
      }
      cursor = end + 1;
    }
    if (hitWords.length === 0) {
      return { x: 16, y: 16, width: 120, height: 28 };
    }
    const minX = Math.min(...hitWords.map((w) => w.x)) - 4;
    const minY = Math.min(...hitWords.map((w) => w.y)) - 3;
    const maxX = Math.max(...hitWords.map((w) => w.x + w.width)) + 4;
    const maxY = Math.max(...hitWords.map((w) => w.y + w.height)) + 3;
    return {
      x: Math.max(0, minX),
      y: Math.max(0, minY),
      width: Math.max(12, maxX - minX),
      height: Math.max(12, maxY - minY),
    };
  }

  function applyMaskForPii(match: PiiMatch) {
    const rect = maskRectForPiiMatch(match);
    const mask = createOpaqueMaskAnnotation(rect, {
      fillColor: maskColor,
      label: match.kind,
    });
    annotations = [...annotations, mask];
    selectedAnnotationId = mask.id;
  }

  function applyAllPiiMasks() {
    const added = piiMatches.map((m) =>
      createOpaqueMaskAnnotation(maskRectForPiiMatch(m), {
        fillColor: maskColor,
        label: m.kind,
      })
    );
    annotations = [...annotations, ...added];
    showToast(tp("edit.piiFoundOne", "edit.piiFoundMany", added.length));
  }

  async function onTransform(rotateDeg: number, flipH = false, flipV = false) {
    const b64 = overlaySession.croppedDataUrl?.split(",")[1];
    if (!b64) return;
    try {
      const nextB64 = await backend.transformImage(b64, rotateDeg, flipH, flipV);
      overlaySession.croppedDataUrl = `data:image/png;base64,${nextB64}`;
      annotations = [];
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onApplyWarp() {
    const b64 = overlaySession.croppedDataUrl?.split(",")[1];
    if (!b64 || cropFrame.naturalW <= 0 || cropFrame.naturalH <= 0) return;
    const corners = warpCorners.map((c) => [c.x, c.y]) as [
      [number, number],
      [number, number],
      [number, number],
      [number, number],
    ];
    try {
      const warpedB64 = await backend.warpPerspective(
        b64,
        corners,
        Math.round(cropFrame.naturalW),
        Math.round(cropFrame.naturalH)
      );
      overlaySession.croppedDataUrl = `data:image/png;base64,${warpedB64}`;
      warpActive = false;
      annotations = [];
      showToast(t("edit.perspectiveWarp"));
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function openOcrPanel() {
    activePanel = activePanel === "ocr" ? null : "ocr";
    if (activePanel === "ocr") {
      try {
        ocrLanguages = await backend.listOcrLanguages();
      } catch {}
    }
  }

  async function onRunOcr(copyToClipboard = true) {
    playSound("tap");
    let b64 = overlaySession.croppedDataUrl?.split(",")[1];
    if (!b64) return;
    try {
      if (preprocessEnabled) {
        const pre = await withTimeout(
          backend.preprocessForOcr(b64, preprocessOpts),
          15_000,
          "Preprocess"
        );
        b64 = pre.image_base64;
        lastSkewDeg = pre.estimated_skew_deg;
      }
      const doc = await withTimeout(
        backend.ocr(b64, captureOcrLang || settings.ocrLanguageTag || "eng"),
        15_000,
        "OCR"
      );
      if (doc.words.length === 0) {
        showToast("No text found");
        return;
      }
      overlaySession.ocrWords = doc.words;
      const text = doc.words.map((w) => w.text).join(" ");
      editableSearchQuery = text;
      if (copyToClipboard) {
        void navigator.clipboard.writeText(text).catch(() => {});
        showToast(`${t("common.copied")}: ${text.slice(0, 60)}`);
      } else {
        showToast(tp("ocr.wordCountOne", "ocr.wordCountMany", doc.words.length));
      }
    } catch (e) {
      showToast(`OCR failed: ${e}`, true);
    }
  }

  async function onExtractTable(delimiter: "," | "\t") {
    if (overlaySession.ocrWords.length === 0) await onRunOcr(false);
    if (overlaySession.ocrWords.length === 0) return;
    try {
      const out = await backend.extractTableDelimited(overlaySession.ocrWords, delimiter);
      tablePreview = out;
      void navigator.clipboard.writeText(out).catch(() => {});
      showToast(delimiter === "," ? t("ocr.exportCsv") : t("ocr.exportTsv"));
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onCopyCode() {
    if (overlaySession.ocrWords.length === 0) await onRunOcr(false);
    if (overlaySession.ocrWords.length === 0) return;
    try {
      const code = await backend.formatCodePreservingIndent(overlaySession.ocrWords);
      void navigator.clipboard.writeText(code).catch(() => {});
      showToast(`${t("ocr.copyCode")} (${t("common.copied")})`);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onMoveOcrWord(index: number, delta: -1 | 1) {
    const words = overlaySession.ocrWords;
    const nextIdx = index + delta;
    if (nextIdx < 0 || nextIdx >= words.length) return;
    const order = words.map((_, i) => i);
    const tmp = order[index]!;
    order[index] = order[nextIdx]!;
    order[nextIdx] = tmp;
    try {
      overlaySession.ocrWords = await backend.reorderOcrBlocks(words, order);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function openTranslatePanel() {
    activePanel = activePanel === "translate" ? null : "translate";
    if (activePanel === "translate") {
      void backend
        .checkOfflineTranslationStatus()
        .then((s) => (offlineStatus = s))
        .catch(() => {});
      void backend
        .listTtsVoices()
        .then((v) => (ttsVoices = v))
        .catch(() => {});
    }
  }

  async function onOcrTranslate() {
    playSound("tap");
    let text = ocrFullText;
    if (!text) {
      await onRunOcr(false);
      text = (overlaySession.ocrWords ?? []).map((w) => w.text).join(" ").trim();
    }
    if (!text) {
      showToast("No text; run Text first", true);
      return;
    }
    try {
      const lines = text
        .split(/\n+|(?<=[.!?])\s+/)
        .map((s) => s.trim())
        .filter(Boolean);
      const segs = await withTimeout(
        backend.translateSegments(
          lines.length > 0 ? lines : [text],
          targetLang.trim() || undefined,
          sourceLang.trim() || undefined
        ),
        15_000,
        "Translate"
      );
      bilingualSegments = segs;
      const joined = segs.map((s) => s.translated).join(" ").trim();
      translationResult = joined;
      activePanel = "translate";
      void navigator.clipboard.writeText(joined).catch(() => {});
      showToast(`${t("common.copied")}: ${joined.slice(0, 60)}`);
    } catch (e) {
      showToast(`Translation failed: ${e}`, true);
    }
  }

  async function onRetranslateSegment(index: number) {
    const seg = bilingualSegments[index];
    if (!seg) return;
    try {
      const res = await backend.translateSegments(
        [seg.original],
        targetLang.trim() || undefined,
        sourceLang.trim() || undefined
      );
      if (res[0]) {
        bilingualSegments = bilingualSegments.map((s, i) => (i === index ? res[0]! : s));
      }
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onToggleOverlayBlocks() {
    showOverlayBlocks = !showOverlayBlocks;
    if (!showOverlayBlocks) return;
    try {
      const saved = await backend.loadOverlayBlocks().catch(() => []);
      if (saved.length > 0) {
        overlayBlocks = saved;
      } else {
        overlayBlocks = bilingualSegments.map((seg, i) => ({
          id: `blk-${i + 1}`,
          x: 16,
          y: 16 + i * 36,
          width: 240,
          height: 28,
          original_text: seg.original,
          translated_text: seg.translated,
          source_lang: sourceLang || "auto",
          target_lang: targetLang,
          is_edited: false,
        }));
      }
    } catch {}
  }

  async function onSaveOverlayBlocks() {
    try {
      await backend.saveOverlayBlocks(overlayBlocks);
      showToast(t("common.save"));
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onStopSpeak() {
    try {
      await backend.stopSpeaking();
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    } finally {
      ttsSpeaking = false;
    }
  }

  async function onSpeakText() {
    if (ttsSpeaking) {
      await onStopSpeak();
      return;
    }
    const text =
      translationResult ||
      bilingualSegments.map((s) => s.translated).join(" ") ||
      ocrFullText;
    if (!text.trim()) return;
    ttsSpeaking = true;
    try {
      await backend.speakText(text, selectedVoiceLang || targetLang || undefined);
    } catch (e) {
      ttsSpeaking = false;
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onOcrTranslateImage() {
    playSound("tap");
    const jpeg = await getBurnedInBase64("jpeg", 90);
    if (!jpeg) return;
    try {
      const result = await withTimeout(
        backend.translateImage(jpeg, (targetLang.trim() || undefined) as unknown as string),
        25_000,
        "Image translate"
      );
      overlaySession.croppedDataUrl = `data:image/png;base64,${result.translatedPngBase64}`;
      showToast("Translated image ready");
    } catch (e) {
      showToast(`Translation failed: ${e}`, true);
    }
  }

  async function openSearchPanel() {
    activePanel = activePanel === "search" ? null : "search";
    if (!editableSearchQuery && ocrFullText) {
      editableSearchQuery = ocrFullText;
    }
    if (activePanel === "search") {
      try {
        sharingDisclosure = await backend.getSharingDisclosure(searchProvider);
      } catch {
        sharingDisclosure = null;
      }
    }
  }

  async function loadDisclosure(providerId: string) {
    try {
      sharingDisclosure = await backend.getSharingDisclosure(providerId);
    } catch {
      sharingDisclosure = null;
    }
  }

  async function onOcrSearchText() {
    playSound("tap");
    const query = (editableSearchQuery || selectedOcrWord || ocrFullText).trim();
    if (!query) {
      showToast("No text; run Text first", true);
      return;
    }
    try {
      await withTimeout(
        backend.openSearchAdvanced(
          settings.textSearchEngineId,
          query,
          undefined,
          domainFilter.trim() || undefined,
          exactPhrase
        ),
        10_000,
        "Search"
      );
      showToast(`${t("common.search")}: ${query.slice(0, 60)}`);
    } catch (e) {
      showToast(`Search failed: ${e}`, true);
    }
  }

  async function onPreviewAndPrepareMultiSearch() {
    const query = (editableSearchQuery || ocrFullText).trim();
    if (!query || multiEngineIds.length === 0) return;
    try {
      multiPreviewUrls = await Promise.all(
        multiEngineIds.map((id) => {
          const custom = settings.customSearchEngines.find((c) => c.id === id);
          return backend.previewSearchUrl(
            id,
            query,
            custom?.urlTemplate || undefined,
            domainFilter.trim() || undefined,
            exactPhrase
          );
        })
      );
      confirmMultiPending = true;
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onConfirmMultiSearch() {
    const query = (editableSearchQuery || ocrFullText).trim();
    confirmMultiPending = false;
    try {
      await backend.openMultiSearch(
        multiEngineIds,
        query,
        undefined,
        domainFilter.trim() || undefined,
        exactPhrase,
        true
      );
      showToast(`${t("search.multiEngine")}: ${multiEngineIds.length}`);
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  function selectProvider(id: string) {
    playSound("tap");
    searchProvider = id;
    settings.searchProviderId = id;
    searchMenuOpen = false;
    void loadDisclosure(id);
    void onSearchProvider();
  }

  async function executeVisualSearch(providerId: string, b64: string, confirmed: boolean) {
    try {
      const res = (await withTimeout(
        backend.searchVisualWithOptions(providerId, b64, {
          contextText: visualSearchContext.trim() || null,
          selfHostedUrl: settings.selfHostedVisualUrl || null,
          blockedProviders: settings.blockedProviders,
          confirmProviders: settings.confirmProviders,
          confirmed,
        }),
        25_000,
        `Search (${providerId})`
      )) as { url?: unknown; contextUrl?: unknown; results?: Array<{ url?: unknown }> } | null | undefined;
      const contextUrl = typeof res?.contextUrl === "string" ? res.contextUrl.trim() : "";
      const directUrl = typeof res?.url === "string" ? res.url.trim() : "";
      const firstResultUrl =
        Array.isArray(res?.results) && typeof res.results[0]?.url === "string"
          ? res.results[0].url.trim()
          : "";
      const urlToOpen =
        contextUrl || (providerId === "selfhosted" ? directUrl || firstResultUrl : "");
      if (urlToOpen) {
        await backend.openUrl(urlToOpen);
      }
      showToast(`Searching via ${providerId}...`);
    } catch (e) {
      showToast(`Search failed: ${e}`, true);
    }
  }

  async function onSearchProvider() {
    if (settings.blockedProviders.includes(searchProvider)) {
      showToast(t("search.providerBlocked", { provider: searchProvider }), true);
      return;
    }
    await runWithOptionalReview(t("cmd.searchVisual"), async (burnedB64) => {
      if (settings.confirmProviders.includes(searchProvider)) {
        pendingVisualConfirm = { providerId: searchProvider, b64: burnedB64 };
        return;
      }
      await executeVisualSearch(searchProvider, burnedB64, true);
    });
  }

  async function onScanQr() {
    playSound("tap");
    const b64 = await getBurnedInBase64("png", 100);
    if (!b64) return;
    try {
      const codes = await withTimeout(backend.scanAllCodes(b64), 10_000, "QR");
      detectedCodes = codes;
      activePanel = "qr";
      if (codes.length > 0) {
        showToast(tp("qr.multiDetectedOne", "qr.multiDetectedMany", codes.length));
      } else {
        showToast("No QR code found");
      }
    } catch (e) {
      showToast(`QR scan failed: ${e}`, true);
    }
  }

  async function onGenerateQr() {
    const txt = qrGenInput.trim();
    if (!txt) return;
    try {
      const pngB64 = await backend.generateQrPng(txt, 256);
      qrGenImageUrl = `data:image/png;base64,${pngB64}`;
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onCopyGeneratedQr() {
    const b64 = qrGenImageUrl?.split(",")[1];
    if (!b64) return;
    try {
      await backend.copyImage(b64);
      showToast(t("common.copied"));
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onSaveGeneratedQr() {
    const b64 = qrGenImageUrl?.split(",")[1];
    if (!b64) return;
    try {
      const path = await backend.saveExportFile(
        b64,
        `qr-${Date.now()}.png`,
        "PNG image",
        ["png"]
      );
      if (path) {
        showToast(`${t("common.save")}: ${path}`);
      }
    } catch (e) {
      showToast(`${t("common.error")}: ${e}`, true);
    }
  }

  async function onCopyImage() {
    playSound("tap");
    await runWithOptionalReview(t("cmd.copyImage"), async (burnedB64) => {
      await backend.copyImage(burnedB64);
      showToast(t("common.copied"));
    });
  }

  async function formatExportBaseName(width: number, height: number): Promise<string> {
    const counter = exportCounter++;
    try {
      const name = await backend.formatFilenameTemplate(
        settings.filenameTemplate,
        width,
        height,
        counter
      );
      if (name && name.trim()) return name.trim();
    } catch {
      // Fallback when template formatting is unavailable
    }
    return `zeroflow-${Date.now()}-${counter}`;
  }

  async function onSaveImage() {
    playSound("tap");
    await runWithOptionalReview(t("cmd.saveImage"), async (burnedB64) => {
      try {
        const encoded = await backend.encodeImageFormat(
          burnedB64,
          exportFormat,
          exportQuality
        );
        if (encoded.fallback_note) showToast(encoded.fallback_note);
        const baseName = await formatExportBaseName(encoded.width, encoded.height);
        const isJpeg = encoded.format === "jpeg" || encoded.format === "jpg";
        const isWebp = encoded.format === "webp";
        const ext = isJpeg ? "jpg" : isWebp ? "webp" : "png";
        const filterName = isJpeg ? "JPEG image" : isWebp ? "WebP image" : "PNG image";
        const extensions = isJpeg ? ["jpg", "jpeg"] : isWebp ? ["webp"] : ["png"];
        const path = await backend.saveExportFile(
          encoded.data_base64,
          `${baseName}.${ext}`,
          filterName,
          extensions
        );
        if (path) {
          showToast(`${t("common.save")}: ${path}`);
        }
      } catch (e) {
        showToast(`Save failed: ${e}`, true);
      }
    });
  }

  function base64ToBytes(b64: string): number[] {
    const bin = atob(b64);
    const out = new Array<number>(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  async function onSaveToNamedFolder(folderPath: string) {
    await runWithOptionalReview(t("library.namedFolders"), async (burnedB64) => {
      try {
        const encoded = await backend.encodeImageFormat(burnedB64, exportFormat, exportQuality);
        const name = await backend.formatFilenameTemplate(
          settings.filenameTemplate,
          encoded.width,
          encoded.height,
          exportCounter++
        );
        const saved = await backend.saveToNamedFolder(
          folderPath,
          `${name}.${encoded.format}`,
          base64ToBytes(encoded.data_base64)
        );
        showToast(`${t("common.save")}: ${saved}`);
      } catch (e) {
        showToast(`${t("common.error")}: ${e}`, true);
      }
    });
  }

  async function onExportPdf(kind: "image" | "searchable" | "bilingual" | "multipage") {
    await runWithOptionalReview(t("edit.exportPdf"), async (burnedB64) => {
      try {
        let pdfBase64 = "";
        if (kind === "image") {
          pdfBase64 = await backend.exportImagePdf(burnedB64, pdfPageSize, pdfMarginPt);
        } else if (kind === "searchable") {
          const words = overlaySession.ocrWords.map((w) => ({
            text: w.text,
            x: w.x,
            y: w.y,
            width: w.width,
            height: w.height,
          }));
          pdfBase64 = await backend.exportSearchablePdf(burnedB64, words);
        } else if (kind === "bilingual") {
          const pairs: [string, string][] =
            bilingualSegments.length > 0
              ? bilingualSegments.map((s) => [s.original, s.translated])
              : [[ocrFullText, translationResult || ""]];
          pdfBase64 = await backend.exportBilingualPdf(burnedB64, pairs);
        } else {
          if (multipageQueue.length === 0) return;
          pdfBase64 = await backend.exportMultipagePdf(multipageQueue);
        }
        const width = cropFrame.naturalW || overlaySession.selectionBounds?.width || 0;
        const height = cropFrame.naturalH || overlaySession.selectionBounds?.height || 0;
        const baseName = await formatExportBaseName(width, height);
        const outPath = await backend.saveExportFile(
          pdfBase64,
          `${baseName}.pdf`,
          "PDF document",
          ["pdf"]
        );
        if (outPath) {
          if (kind === "multipage") multipageQueue = [];
          showToast(`${t("edit.exportPdf")}: ${outPath}`);
        }
      } catch (e) {
        showToast(`${t("common.error")}: ${e}`, true);
      }
    });
  }

  async function onAddPageToMultipagePdf() {
    const b64 = await getBurnedInBase64("png", 100);
    if (!b64) return;
    multipageQueue = [
      ...multipageQueue,
      {
        image_base64: b64,
        words: overlaySession.ocrWords.map((w) => ({
          text: w.text,
          x: w.x,
          y: w.y,
          width: w.width,
          height: w.height,
        })),
      },
    ];
    showToast(`${t("edit.pdfMultipage")}: ${multipageQueue.length}`);
  }

  async function onExportMarkdown() {
    const destDir = markdownDestDir.trim();
    if (!destDir) {
      showToast(t("library.namedFolders"), true);
      return;
    }
    await runWithOptionalReview(t("library.exportMarkdown"), async (burnedB64) => {
      try {
        const res = await backend.exportMarkdownNote(
          destDir,
          markdownTitle.trim() || "capture",
          base64ToBytes(burnedB64),
          ocrFullText
        );
        showToast(`${t("library.exportMarkdown")}: ${res.markdownPath}`);
      } catch (e) {
        showToast(`${t("common.error")}: ${e}`, true);
      }
    });
  }

  async function onSaveToLibrary(collectionOverride?: string) {
    const collectionId = (collectionOverride ?? saveCollectionName).trim() || null;
    await runWithOptionalReview(t("cmd.saveToLibrary"), async (burnedB64) => {
      try {
        const res = await backend.saveCaptureToLibrary(
          burnedB64,
          ocrFullText,
          [],
          collectionId
        );
        showToast(res.isDuplicate ? t("library.duplicateWarning") : t("common.save"));
      } catch (e) {
        showToast(`${t("common.error")}: ${e}`, true);
      }
    });
  }

  function onReopenLibraryItem(loaded: LoadedLibraryImage) {
    loadDataUrlIntoCrop(`data:${loaded.mimeType};base64,${loaded.imageBase64}`);
  }

  async function toggleAskAi() {
    playSound("tap");
    askAiOpen = !askAiOpen;
    if (askAiOpen) {
      await tick();
      askAiInput?.focus();
    }
  }

  async function onAskAiSubmit(e: SubmitEvent) {
    e.preventDefault();
    const query = askAiQuery.trim();
    if (!query || askAiBusy) return;
    playSound("tap");
    askAiBusy = true;
    try {
      const response = await withTimeout(backend.askAiText(query), 25_000, "Ask AI");
      if (typeof response === "string" && response.trim()) {
        aiResult = response.trim();
      } else if (response && typeof response === "object") {
        const text =
          (typeof response.answer === "string" && response.answer.trim()) ||
          (typeof response.text === "string" && response.text.trim()) ||
          "";
        if (text) aiResult = text;
        else showToast("Opened AI Mode");
      } else {
        showToast("Opened AI Mode");
      }
    } catch (err) {
      showToast(`AI Mode failed: ${err}`, true);
    } finally {
      askAiBusy = false;
    }
  }

  let musicBusy = $state(false);
  let musicUnlisten: (() => void) | null = null;
  async function stopMusic() {
    try {
      await backend.stopMusicRecognition();
      showToast("Music listening stopped");
    } catch (e) {
      showToast(`Could not stop music listening: ${e}`, true);
    }
    musicBusy = false;
    try {
      musicUnlisten?.();
    } catch {}
    musicUnlisten = null;
  }

  async function onMusic() {
    playSound("tap");
    if (musicBusy) {
      await stopMusic();
      return;
    }
    musicBusy = true;
    try {
      showToast("Listening... keep music playing (12s)");
      const unlisten = await listen<Record<string, unknown>>("zeroflow://music-result", (e) => {
        const r = e.payload;
        musicBusy = false;
        try {
          unlisten();
          musicUnlisten = null;
        } catch {}
        if (r.status === "matched") {
          const rec = (r.recognition ?? r.track) as {
            title?: string;
            artist?: string;
            share_url?: string;
          };
          showToast(`Matched: ${rec?.title ?? "?"} - ${rec?.artist ?? "?"}`);
          if (rec?.share_url) void backend.openUrl(rec.share_url).catch(() => {});
        } else if (r.status === "no_audio") {
          showToast("No audio captured", true);
        } else if (r.status === "no_match") {
          showToast("No match; try louder / longer", true);
        } else {
          showToast((r.error as string) ?? "Music error", true);
        }
      });
      musicUnlisten = unlisten;
      await backend.startMusicRecognition();
    } catch (e) {
      showToast(String(e), true);
      musicBusy = false;
      musicUnlisten = null;
    }
  }

  async function onOcrSelect() {
    playSound("tap");
    if (!overlaySession.ocrWords || overlaySession.ocrWords.length === 0) {
      await onRunOcr(false);
    }
    if (overlaySession.ocrWords.length > 0) mode = "text";
  }

  async function onOcrWordSearch(word: string) {
    selectedOcrWord = word;
    editableSearchQuery = word;
    try {
      await withTimeout(
        backend.openSearch(word, searchProvider, settings.textSearchEngineId),
        10_000,
        "Search"
      );
      showToast(`Searching: ${word}`);
    } catch (e) {
      showToast(`Search failed: ${e}`, true);
    }
  }

  async function executeRecipe(recipe: CaptureRecipe) {
    showToast(recipe.name);
    let sawOcrTable = false;
    for (let idx = 0; idx < recipe.steps.length; idx++) {
      const step = recipe.steps[idx]!;
      if (step === "capture_region") {
        if (!overlaySession.croppedDataUrl) {
          const remaining = recipe.steps.slice(idx + 1);
          if (remaining.length > 0) {
            pendingRecipeAfterCapture = { ...recipe, steps: remaining };
          }
          resetOverlayState();
          return;
        }
      } else if (step === "capture_last_region") await onRepeatLastRegion();
      else if (step === "capture_fullscreen") {
        const { bounds, path } = createFullScreenSelection(window.innerWidth, window.innerHeight);
        await onComplete(bounds, path);
      } else if (step === "capture_window") await onCaptureWindow();
      else if (step === "apply_pii_masks") {
        await onDetectPii();
        applyAllPiiMasks();
      } else if (step === "ocr") {
        sawOcrTable = false;
        await onRunOcr(false);
      } else if (step === "ocr_table") {
        sawOcrTable = true;
        await onExtractTable(",");
      } else if (step === "ocr_code") {
        sawOcrTable = false;
        await onCopyCode();
      } else if (step === "translate_text") await onOcrTranslate();
      else if (step === "translate_image") await onOcrTranslateImage();
      else if (step === "scan_qr") await onScanQr();
      else if (step === "copy_text") {
        if (!sawOcrTable && ocrFullText) {
          void navigator.clipboard.writeText(ocrFullText).catch(() => {});
        }
      } else if (step === "copy_image") await onCopyImage();
      else if (step === "save_image") await onSaveImage();
      else if (step === "save_to_folder") {
        const folderPath =
          settings.namedFolders[0]?.path || markdownDestDir.trim() || settings.libraryPath.trim();
        if (folderPath) {
          await onSaveToNamedFolder(folderPath);
        } else {
          showToast(t("library.namedFolders"), true);
        }
      } else if (step === "save_to_library") await onSaveToLibrary();
      else if (step === "export_pdf") await onExportPdf("image");
      else if (step === "export_markdown") await onExportMarkdown();
      else if (step === "search_visual") await onSearchProvider();
      else if (step === "search_text") await onOcrSearchText();
      else if (step === "tts_speak") await onSpeakText();
    }
  }

  async function executeQuickAction(action: string) {
    switch (action) {
      case "copy_image":
      case "edit.copyImage":
        await onCopyImage();
        break;
      case "save_image":
      case "edit.saveImage":
        await onSaveImage();
        break;
      case "copy_text":
        if (ocrFullText) {
          void navigator.clipboard.writeText(ocrFullText).catch(() => {});
          showToast(`${t("common.copied")}: ${ocrFullText.slice(0, 60)}`);
        } else if (overlaySession.croppedDataUrl) {
          await onRunOcr(true);
        }
        break;
      case "ocr":
      case "ocr.recognize":
        await onRunOcr(true);
        break;
      case "ocr_table":
      case "ocr.extractTable":
        await onExtractTable(",");
        break;
      case "ocr_code":
      case "ocr.copyCode":
        await onCopyCode();
        break;
      case "translate":
      case "translate_text":
      case "translate.text":
        await onOcrTranslate();
        break;
      case "translate_image":
      case "translate.image":
        await onOcrTranslateImage();
        break;
      case "tts_speak":
      case "translate.speak":
        await onSpeakText();
        break;
      case "scan_qr":
      case "media.scanQr":
        await onScanQr();
        break;
      case "recognize_music":
      case "media.recognizeMusic":
        await onMusic();
        break;
      case "search_visual":
      case "search.visual":
        await onSearchProvider();
        break;
      case "search_text":
        await onOcrSearchText();
        break;
      case "search_multi":
      case "search.multi":
        await openSearchPanel();
        break;
      case "save_to_library":
      case "library.save":
        await onSaveToLibrary();
        break;
      case "export_pdf":
      case "edit.exportPdf":
        await onExportPdf("image");
        break;
      case "export_markdown":
      case "library.exportMarkdown":
        await onExportMarkdown();
        break;
      case "apply_pii_masks":
      case "edit.maskPii":
        await onDetectPii();
        applyAllPiiMasks();
        break;
      case "capture_region":
      case "capture.region":
        resetOverlayState();
        break;
      case "capture_last_region":
      case "capture.repeatLast":
        await onRepeatLastRegion();
        break;
      case "capture_fullscreen":
      case "capture.fullscreen": {
        const { bounds, path } = createFullScreenSelection(window.innerWidth, window.innerHeight);
        await onComplete(bounds, path);
        break;
      }
      case "capture_window":
      case "capture.window":
        await onCaptureWindow();
        break;
      case "save_to_folder": {
        const folderPath =
          settings.namedFolders[0]?.path || markdownDestDir.trim() || settings.libraryPath.trim();
        if (folderPath) {
          await onSaveToNamedFolder(folderPath);
        } else {
          showToast(t("library.namedFolders"), true);
        }
        break;
      }
      default:
        await executeCommandAction(action);
        break;
    }
  }

  async function executeCommandAction(actionId: string, payload?: unknown) {
    switch (actionId) {
      case "capture.region":
        resetOverlayState();
        break;
      case "capture.repeatLast":
        await onRepeatLastRegion();
        break;
      case "capture.fullscreen": {
        const { bounds, path } = createFullScreenSelection(window.innerWidth, window.innerHeight);
        await onComplete(bounds, path);
        break;
      }
      case "capture.delayed3s":
        await onDelayedCapture(3);
        break;
      case "capture.window":
        await onCaptureWindow();
        break;
      case "edit.copyImage":
        await onCopyImage();
        break;
      case "edit.saveImage":
        await onSaveImage();
        break;
      case "edit.maskPii":
        await onDetectPii();
        break;
      case "edit.compareOriginal":
        compareOriginalMode = !compareOriginalMode;
        break;
      case "edit.exportPdf":
        activePanel = "export";
        break;
      case "ocr.recognize":
        await onRunOcr(true);
        break;
      case "ocr.extractTable":
        await onExtractTable(",");
        break;
      case "ocr.copyCode":
        await onCopyCode();
        break;
      case "translate.text":
        await onOcrTranslate();
        break;
      case "translate.image":
        await onOcrTranslateImage();
        break;
      case "translate.speak":
        await onSpeakText();
        break;
      case "search.visual":
        await onSearchProvider();
        break;
      case "search.multi":
        await openSearchPanel();
        break;
      case "library.save":
        await onSaveToLibrary();
        break;
      case "library.exportMarkdown":
        activePanel = "export";
        break;
      case "media.scanQr":
        await onScanQr();
        break;
      case "media.recognizeMusic":
        await onMusic();
        break;
      case "system.openSettings":
        await backend.openSettings();
        break;
      case "system.toggleHighContrast":
        settings.highContrast = !settings.highContrast;
        void backend.setSettings({ highContrast: settings.highContrast }).catch(() => {});
        break;
      case "recipe.run":
        if (payload) await executeRecipe(payload as CaptureRecipe);
        break;
    }
  }

  function finishOnboarding() {
    settings.onboardingCompleted = true;
    void backend.setSettings({ onboardingCompleted: true }).catch(() => {});
  }

  function onCloseCrop() {
    playSound("tap");
    pendingPostCropAction = null;
    pendingRecipeAfterCapture = null;
    stopRecurringTimer();
    void backend.closeOverlay();
  }

  function onCancel() {
    playSound("tap");
    pendingPostCropAction = null;
    pendingRecipeAfterCapture = null;
    stopRecurringTimer();
    void backend.closeOverlay();
  }
</script>

{#if isVisible}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="overlay-container"
    class:high-contrast={settings.highContrast}
    class:reduced-motion={settings.reducedMotion}
    style="--zf-accent: {accentCss}; --zf-ui-scale: {uiScale};"
    ondragover={(e) => e.preventDefault()}
    ondrop={(e) => {
      e.preventDefault();
      const file = e.dataTransfer?.files?.[0];
      if (file && file.type.startsWith("image/")) loadImageFile(file);
    }}
  >
    <input
      bind:this={importInputEl}
      type="file"
      accept="image/*"
      class="sr-only"
      onchange={(e) => {
        const f = (e.currentTarget as HTMLInputElement).files?.[0];
        if (f) loadImageFile(f);
      }}
    />

    {#if overlaySession.screenshotDataUrl}
      <img class="backdrop" src={overlaySession.screenshotDataUrl} alt="" />
    {/if}
    <div class="dim"></div>

    {#if diagnostics && (diagnostics.last_error || !diagnostics.portal_available || showDiagnostics)}
      <div class="diag-banner" role="status">
        <span>
          {t("capture.portalBackend", {
            backend: diagnostics.backend,
            session: diagnostics.session_type,
          })}
          {#if diagnostics.last_error} - {diagnostics.last_error}{/if}
        </span>
        <button type="button" class="chip" onclick={() => void onReconnectBackend()}>
          {t("capture.reconnect")}
        </button>
        <button type="button" class="chip close-chip" onclick={() => (showDiagnostics = false)}>
          ✕
        </button>
      </div>
    {/if}

    {#if delayedCountdown !== null}
      <div class="countdown-badge" role="status" aria-live="polite">
        {t("capture.delayedCountdown", { seconds: delayedCountdown })}
      </div>
    {/if}

    {#if recurringTimerActive}
      <div class="timer-pill" role="status">
        <span>● {t("recipes.recurringTimer")} ({recurringCount})</span>
        <button type="button" class="chip" onclick={stopRecurringTimer}>
          {t("recipes.stopTimer")}
        </button>
      </div>
    {/if}

    {#if mode === "crop" && overlaySession.croppedDataUrl}
      <div class="crop-panel">
        {#if compareOriginalMode && originalCroppedDataUrl && compareOriginalBurnedUrl}
          <div class="compare-stage">
            <div class="compare-wrapper">
              <img class="crop-preview" src={compareOriginalBurnedUrl} alt={t("common.edited")} />
              <div class="compare-left" style="width: {compareSplitPct}%;">
                <img class="crop-preview" src={originalCroppedDataUrl} alt={t("common.original")} />
              </div>
              <span class="compare-tag left">{t("common.original")}</span>
              <span class="compare-tag right">{t("common.edited")}</span>
            </div>
            <input
              type="range"
              min="0"
              max="100"
              bind:value={compareSplitPct}
              aria-label={t("edit.compareToggle")}
            />
          </div>
        {:else}
          <div class="preview-stage">
            <img
              bind:this={cropPreviewImg}
              class="crop-preview"
              src={overlaySession.croppedDataUrl}
              alt="Selection"
              onload={measureCropPreview}
            />
            <canvas
              bind:this={annotationCanvas}
              class="annotation-layer"
              class:interactive={activePanel === "annotate"}
              onpointerdown={onAnnotationPointerDown}
              onpointermove={onAnnotationPointerMove}
              onpointerup={onAnnotationPointerUp}
            ></canvas>
            {#if showOverlayBlocks && overlayBlocks.length > 0}
              <div class="translated-blocks-layer">
                {#each overlayBlocks as blk (blk.id)}
                  <div class="translated-block-item">
                    <small>{blk.original_text}</small>
                    <input
                      type="text"
                      bind:value={blk.translated_text}
                      oninput={() => (blk.is_edited = true)}
                    />
                  </div>
                {/each}
                <button type="button" class="chip primary" onclick={() => void onSaveOverlayBlocks()}>
                  {t("common.save")}
                </button>
              </div>
            {/if}
          </div>
        {/if}

        {#if activePanel === "annotate"}
          <section class="drawer-card" aria-label={t("edit.annotate")}>
            <div class="drawer-row">
              <button type="button" class="chip" class:active={activeTool === "select"} onclick={() => (activeTool = "select")}>Select</button>
              <button type="button" class="chip" class:active={activeTool === "arrow"} onclick={() => (activeTool = "arrow")}>{t("edit.arrow")}</button>
              <button type="button" class="chip" class:active={activeTool === "rect"} onclick={() => (activeTool = "rect")}>{t("edit.rect")}</button>
              <button type="button" class="chip" class:active={activeTool === "opaqueMask"} onclick={() => (activeTool = "opaqueMask")}>{t("edit.opaqueMask")}</button>
              <button type="button" class="chip" class:active={activeTool === "stepMarker"} onclick={() => (activeTool = "stepMarker")}>{t("edit.stepMarker")}</button>
              <input type="color" bind:value={annotationColor} aria-label="Annotation color" />
              <button type="button" class="chip" onclick={() => (annotations = annotations.slice(0, -1))} disabled={annotations.length === 0}>Undo</button>
              <button type="button" class="chip" onclick={() => { annotations = []; selectedAnnotationId = null; }} disabled={annotations.length === 0}>{t("common.clear")}</button>
            </div>
            <div class="drawer-row">
              <button type="button" class="chip" onclick={() => void onDetectPii()}>{t("edit.detectPii")}</button>
              <label class="inline-check">
                <input type="checkbox" bind:checked={reviewBeforeSend} />
                <span>{t("edit.reviewBeforeSend")}</span>
              </label>
              <button type="button" class="chip" class:active={compareOriginalMode} onclick={() => (compareOriginalMode = !compareOriginalMode)}>
                {t("edit.compareToggle")}
              </button>
              <button type="button" class="chip" onclick={() => void onTransform(-90)}>{t("edit.rotateLeft")}</button>
              <button type="button" class="chip" onclick={() => void onTransform(90)}>{t("edit.rotateRight")}</button>
              <button type="button" class="chip" onclick={() => void onTransform(0, true, false)}>{t("edit.flipH")}</button>
              <button type="button" class="chip" onclick={() => void onTransform(0, false, true)}>{t("edit.flipV")}</button>
              <button type="button" class="chip" class:active={warpActive} onclick={() => { warpActive = !warpActive; measureCropPreview(); }}>
                {t("edit.perspectiveWarp")}
              </button>
              {#if warpActive}
                <button type="button" class="chip primary" onclick={() => void onApplyWarp()}>{t("common.apply")}</button>
              {/if}
            </div>
            {#if piiMatches.length > 0}
              <div class="drawer-row pii-list">
                <span>{tp("edit.piiFoundOne", "edit.piiFoundMany", piiMatches.length)}:</span>
                {#each piiMatches as match, idx (`${match.start}-${idx}`)}
                  <button type="button" class="chip" onclick={() => applyMaskForPii(match)}>
                    + {match.kind}: {match.value}
                  </button>
                {/each}
                <button type="button" class="chip primary" onclick={applyAllPiiMasks}>Mask all</button>
              </div>
            {/if}
          </section>
        {:else if activePanel === "ocr"}
          <section class="drawer-card" aria-label={t("ocr.recognize")}>
            <div class="drawer-row">
              <label class="inline-check">
                <span>{t("ocr.languages")}:</span>
                <select class="mini-input" bind:value={captureOcrLang}>
                  {#each ocrLanguages.installed as lang (lang)}
                    <option value={lang}>{lang}</option>
                  {/each}
                </select>
              </label>
              <label class="inline-check">
                <input type="checkbox" bind:checked={preprocessEnabled} />
                <span>{t("ocr.preprocess")}</span>
              </label>
              {#if preprocessEnabled}
                <label class="inline-check">
                  <span>{t("ocr.contrast")}</span>
                  <input type="range" min="0.5" max="2.5" step="0.1" bind:value={preprocessOpts.contrast} />
                </label>
                <label class="inline-check">
                  <input
                    type="checkbox"
                    bind:checked={preprocessOpts.auto_otsu}
                    onchange={() => {
                      preprocessOpts.threshold = preprocessOpts.auto_otsu ? null : manualThreshold;
                    }}
                  />
                  <span>Auto {t("ocr.threshold")}</span>
                </label>
                <label class="inline-check">
                  <span>{t("ocr.threshold")} ({preprocessOpts.auto_otsu ? "auto" : manualThreshold})</span>
                  <input
                    type="range"
                    min="0"
                    max="255"
                    step="1"
                    bind:value={manualThreshold}
                    aria-label={t("ocr.threshold")}
                    oninput={() => {
                      preprocessOpts.auto_otsu = false;
                      preprocessOpts.threshold = manualThreshold;
                    }}
                  />
                </label>
                <label class="inline-check">
                  <input type="checkbox" bind:checked={preprocessOpts.invert} />
                  <span>{t("ocr.invert")}</span>
                </label>
                <label class="inline-check">
                  <input type="checkbox" bind:checked={preprocessOpts.deskew} />
                  <span>{t("ocr.deskew")}</span>
                </label>
              {/if}
              {#if lastSkewDeg !== null}
                <span class="mini-badge">skew: {lastSkewDeg.toFixed(1)}°</span>
              {/if}
            </div>
            <div class="drawer-row">
              <button type="button" class="chip primary" onclick={() => void onRunOcr(true)}>{t("ocr.recognize")}</button>
              <button type="button" class="chip" onclick={() => void onOcrSelect()}>Select words</button>
              <button type="button" class="chip" onclick={() => void onExtractTable(",")}>{t("ocr.exportCsv")}</button>
              <button type="button" class="chip" onclick={() => void onExtractTable("\t")}>{t("ocr.exportTsv")}</button>
              <button type="button" class="chip" onclick={() => void onCopyCode()}>{t("ocr.copyCode")}</button>
              <button type="button" class="chip" class:active={showReadingOrder} onclick={() => (showReadingOrder = !showReadingOrder)}>
                {t("ocr.readingOrder")}
              </button>
            </div>
            {#if tablePreview}
              <pre class="mini-pre">{tablePreview}</pre>
            {/if}
            {#if showReadingOrder && overlaySession.ocrWords.length > 0}
              <div class="order-list">
                {#each overlaySession.ocrWords.slice(0, 24) as word, idx (idx)}
                  <span class="order-chip">
                    {word.text}
                    <button type="button" onclick={() => void onMoveOcrWord(idx, -1)} disabled={idx === 0}>↑</button>
                    <button type="button" onclick={() => void onMoveOcrWord(idx, 1)} disabled={idx === overlaySession.ocrWords.length - 1}>↓</button>
                  </span>
                {/each}
              </div>
            {/if}
          </section>
        {:else if activePanel === "translate"}
          <section class="drawer-card" aria-label={t("translate.title")}>
            <div class="drawer-row">
              <label class="inline-check">
                <span>{t("translate.sourceLang")}</span>
                <input class="mini-input" type="text" bind:value={sourceLang} placeholder="auto" style="width: 68px;" />
              </label>
              <label class="inline-check">
                <span>{t("translate.targetLang")}</span>
                <select class="mini-input" bind:value={targetLang} aria-label={t("translate.targetLang")}>
                  <option value="">Auto (per-app)</option>
                  {#if targetLang && !translationLanguages.some((l) => l.code === targetLang)}
                    <option value={targetLang}>{targetLang}</option>
                  {/if}
                  {#each translationLanguages as lang (lang.code)}
                    <option value={lang.code}>{lang.name}</option>
                  {/each}
                </select>
              </label>
              <button type="button" class="chip primary" onclick={() => void onOcrTranslate()}>{t("translate.title")}</button>
              <button type="button" class="chip" onclick={() => void onOcrTranslateImage()}>{t("cmd.translateImage")}</button>
              <button
                type="button"
                class="chip"
                class:active={ttsSpeaking}
                onclick={() => void (ttsSpeaking ? onStopSpeak() : onSpeakText())}
              >
                {ttsSpeaking ? t("translate.stopSpeaking") : t("translate.speak")}
              </button>
              {#if ttsVoices.length > 0}
                <select class="mini-input" bind:value={selectedVoiceLang} aria-label={t("translate.voice")}>
                  <option value="">{t("translate.voice")}</option>
                  {#each ttsVoices as voice (voice.name)}
                    <option value={voice.language}>{voice.name} ({voice.language})</option>
                  {/each}
                </select>
              {/if}
              <button type="button" class="chip" class:active={showOverlayBlocks} onclick={() => void onToggleOverlayBlocks()}>
                {t("translate.editOverlayText")}
              </button>
              {#if offlineStatus}
                <span class="mini-badge">
                  {offlineStatus.available ? t("translate.offlineAvailable") : t("translate.offlineUnavailable")}
                </span>
              {/if}
            </div>
            {#if bilingualSegments.length > 0}
              <div class="bilingual-list">
                {#each bilingualSegments as seg, idx (idx)}
                  <div class="bilingual-row">
                    <span>{seg.original}</span>
                    <span>→</span>
                    <span>{seg.translated}</span>
                    {#if seg.glossary_applied}
                      <span class="mini-badge">{t("translate.glossaryRule")}</span>
                    {/if}
                    {#if seg.from_memory}
                      <span class="mini-badge">{t("translate.memoryHit")}</span>
                    {/if}
                    <button type="button" class="chip" onclick={() => void onRetranslateSegment(idx)}>
                      {t("translate.retranslateSegment")}
                    </button>
                  </div>
                {/each}
              </div>
            {/if}
          </section>
        {:else if activePanel === "search"}
          <section class="drawer-card" aria-label={t("search.query")}>
            <div class="drawer-row">
              <input
                class="mini-input flex-1"
                type="text"
                bind:value={editableSearchQuery}
                placeholder={t("search.query")}
                aria-label={t("search.query")}
              />
              <input
                class="mini-input"
                type="text"
                bind:value={domainFilter}
                placeholder="site:example.com"
                aria-label={t("search.domainFilter")}
              />
              <label class="inline-check">
                <input type="checkbox" bind:checked={exactPhrase} />
                <span>"{t("search.exactPhrase")}"</span>
              </label>
              <button type="button" class="chip primary" onclick={() => void onOcrSearchText()}>
                {t("common.search")}
              </button>
            </div>
            <div class="drawer-row">
              <input
                class="mini-input flex-1"
                type="text"
                bind:value={visualSearchContext}
                placeholder={t("search.visualWithContext")}
                aria-label={t("search.visualWithContext")}
              />
              <button type="button" class="chip" onclick={() => void onSearchProvider()}>
                {t("cmd.searchVisual")} ({searchProvider})
              </button>
            </div>
            {#if sharingDisclosure}
              <div class="disclosure-badge">
                <strong>{t("search.shareDisclosure", { provider: sharingDisclosure.destinationHost })}</strong>
                <span> · {t("search.dataSent", { items: sharingDisclosure.dataType })}</span>
                {#if sharingDisclosure.intermediaries.length > 0}
                  <span> · {t("search.intermediaries", { items: sharingDisclosure.intermediaries.join(", ") })}</span>
                {/if}
              </div>
            {/if}
            <div class="drawer-row">
              <span>{t("search.multiEngine")}:</span>
              {#each allSearchEngines as eng (eng.id)}
                <label class="inline-check">
                  <input
                    type="checkbox"
                    checked={multiEngineIds.includes(eng.id)}
                    onchange={() => {
                      multiEngineIds = multiEngineIds.includes(eng.id)
                        ? multiEngineIds.filter((x) => x !== eng.id)
                        : [...multiEngineIds, eng.id];
                    }}
                  />
                  <span>{eng.name}</span>
                </label>
              {/each}
              <button type="button" class="chip" onclick={() => void onPreviewAndPrepareMultiSearch()}>
                {t("search.multiEngine")} ({multiEngineIds.length})
              </button>
            </div>
            {#if confirmMultiPending}
              <div class="drawer-row confirm-box">
                <span>{t("search.confirmMulti", { count: multiEngineIds.length })} ({multiPreviewUrls.length})</span>
                <button type="button" class="chip primary" onclick={() => void onConfirmMultiSearch()}>{t("common.confirm")}</button>
                <button type="button" class="chip" onclick={() => (confirmMultiPending = false)}>{t("common.cancel")}</button>
              </div>
            {/if}
          </section>
        {:else if activePanel === "qr"}
          <section class="drawer-card" aria-label={t("qr.structuredPreview")}>
            <div class="drawer-row">
              <strong>{tp("qr.multiDetectedOne", "qr.multiDetectedMany", detectedCodes.length)}</strong>
              <button type="button" class="chip" onclick={() => void onScanQr()}>{t("cmd.scanQr")}</button>
            </div>
            {#each detectedCodes as code, idx (idx)}
              <div class="drawer-row code-row">
                <span class="mini-badge">{code.format}</span>
                <span class="flex-1">{code.text}</span>
                {#if code.preview.kind === "wifi"}
                  <span class="mini-badge">{t("qr.wifiConnect", { ssid: code.preview.ssid })}</span>
                {:else if code.preview.kind === "vCard"}
                  <span class="mini-badge">{code.preview.fullName ?? "vCard"}</span>
                {:else if code.preview.kind === "calendarEvent"}
                  <span class="mini-badge">{code.preview.summary ?? "Event"}</span>
                {:else if code.preview.kind === "url"}
                  <button type="button" class="chip" onclick={() => void backend.openUrl(code.preview.kind === "url" ? code.preview.url : code.text)}>Open</button>
                {/if}
                <button type="button" class="chip" onclick={() => { void navigator.clipboard.writeText(code.text); showToast(t("common.copied")); }}>
                  {t("common.copy")}
                </button>
              </div>
            {/each}
            <div class="drawer-row">
              <input class="mini-input flex-1" type="text" bind:value={qrGenInput} placeholder={t("qr.generate")} />
              <button type="button" class="chip primary" onclick={() => void onGenerateQr()}>{t("qr.generate")}</button>
            </div>
            {#if qrGenImageUrl}
              <div class="drawer-row">
                <img class="qr-gen-img" src={qrGenImageUrl} alt={t("qr.generate")} />
                <button type="button" class="chip" onclick={() => void onCopyGeneratedQr()}>
                  {t("common.copy")}
                </button>
                <button type="button" class="chip" onclick={() => void onSaveGeneratedQr()}>
                  {t("common.save")}
                </button>
              </div>
            {/if}
          </section>
        {:else if activePanel === "export"}
          <section class="drawer-card" aria-label={t("common.export")}>
            <div class="drawer-row">
              <label class="inline-check">
                <span>{t("edit.format")}</span>
                <select class="mini-input" bind:value={exportFormat}>
                  <option value="png">PNG</option>
                  <option value="jpeg">JPEG</option>
                  <option value="webp">WebP</option>
                </select>
              </label>
              {#if exportFormat !== "png"}
                <label class="inline-check">
                  <span>{t("edit.quality")} ({exportQuality}%)</span>
                  <input type="range" min="10" max="100" bind:value={exportQuality} />
                </label>
              {/if}
              <select class="mini-input" bind:value={pdfPageSize} aria-label={t("edit.pdfPageSize")}>
                <option value="a4">A4</option>
                <option value="letter">Letter</option>
                <option value="fit">Fit</option>
              </select>
              <label class="inline-check">
                <span>{t("edit.pdfMargins")}</span>
                <input
                  class="mini-input"
                  type="number"
                  min="0"
                  max="144"
                  step="2"
                  bind:value={pdfMarginPt}
                  aria-label={t("edit.pdfMargins")}
                  style="width: 64px;"
                />
              </label>
              <button type="button" class="chip" onclick={() => void onExportPdf("image")}>{t("edit.exportPdf")}</button>
              <button type="button" class="chip" onclick={() => void onExportPdf("searchable")}>{t("edit.pdfSearchable")}</button>
              <button type="button" class="chip" onclick={() => void onExportPdf("bilingual")}>{t("edit.pdfBilingual")}</button>
              <button type="button" class="chip" onclick={() => void onAddPageToMultipagePdf()}>+ Page ({multipageQueue.length})</button>
              {#if multipageQueue.length > 0}
                <button type="button" class="chip primary" onclick={() => void onExportPdf("multipage")}>{t("edit.pdfMultipage")}</button>
              {/if}
            </div>
            <div class="drawer-row">
              <input class="mini-input" type="text" bind:value={markdownTitle} placeholder="note-title" />
              <input class="mini-input flex-1" type="text" bind:value={markdownDestDir} placeholder={t("library.namedFolders")} />
              <button type="button" class="chip" onclick={() => void onExportMarkdown()}>{t("library.exportMarkdown")}</button>
              <input
                class="mini-input"
                type="text"
                bind:value={saveCollectionName}
                placeholder={t("library.collections")}
                aria-label={t("library.collections")}
              />
              <button type="button" class="chip" onclick={() => void onSaveToLibrary()}>{t("cmd.saveToLibrary")}</button>
              {#each settings.namedFolders as folder (folder.id)}
                <button type="button" class="chip" onclick={() => void onSaveToNamedFolder(folder.path)}>
                  📁 {folder.name}
                </button>
              {/each}
            </div>
          </section>
        {/if}

        {#if translationResult && activePanel !== "translate"}
          <section class="result-card" aria-live="polite" aria-label={t("translate.title")}>
            <div class="result-heading">
              <h2>{t("translate.title")}</h2>
              <button class="result-close" type="button" aria-label={t("common.close")} onclick={() => (translationResult = null)}>×</button>
            </div>
            <p>{translationResult}</p>
          </section>
        {/if}
        {#if aiResult}
          <section class="result-card" aria-live="polite" aria-label="AI Mode result">
            <div class="result-heading">
              <h2>AI Mode</h2>
              <button class="result-close" type="button" aria-label={t("common.close")} onclick={() => (aiResult = null)}>×</button>
            </div>
            <p>{aiResult}</p>
          </section>
        {/if}
        {#if askAiOpen}
          <form class="ask-ai-bar" onsubmit={onAskAiSubmit}>
            <input
              bind:this={askAiInput}
              class="ask-ai-input"
              type="text"
              bind:value={askAiQuery}
              placeholder="Ask AI..."
              aria-label="Ask AI question"
              disabled={askAiBusy}
            />
            <button class="chip primary ask-ai-submit" type="submit" disabled={askAiBusy || !askAiQuery.trim()}>
              {askAiBusy ? "Asking..." : "Ask"}
            </button>
          </form>
        {/if}

        <div class="crop-toolbar" role="toolbar" aria-label="Selection actions">
          {#each orderedToolbarItems as itemId (itemId)}
            {#if itemId === "search"}
              <div class="search-dropdown">
                <button
                  class="chip"
                  class:primary={detectedKind === "image"}
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    searchMenuOpen = !searchMenuOpen;
                    textMenuOpen = false;
                    translateMenuOpen = false;
                  }}
                >
                  {t("common.search")} <span class="caret">▾</span>
                </button>
                {#if searchMenuOpen}
                  <div class="search-menu open">
                    <button class="menu-item" onclick={() => selectProvider("googlelens")}>🌐 Google Lens</button>
                    <button class="menu-item" onclick={() => selectProvider("yandeximages")}>🖼️ Yandex Images</button>
                    <button class="menu-item" onclick={() => selectProvider("pinterest")}>📌 Pinterest</button>
                    <button class="menu-item" onclick={() => selectProvider("tracemoe")}>🔍 trace.moe</button>
                    {#if settings.selfHostedVisualUrl.trim()}
                      <button class="menu-item" onclick={() => selectProvider("selfhosted")}>🏠 Self-hosted</button>
                    {/if}
                    <button class="menu-item" onclick={() => { searchMenuOpen = false; void openSearchPanel(); }}>⚙️ {t("search.multiEngine")}</button>
                  </div>
                {/if}
              </div>
            {:else if itemId === "text"}
              <div class="search-dropdown">
                <button
                  class="chip"
                  class:primary={detectedKind === "text"}
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    textMenuOpen = !textMenuOpen;
                    searchMenuOpen = false;
                    translateMenuOpen = false;
                  }}
                >
                  {t("ocr.recognize")} <span class="caret">▾</span>
                </button>
                {#if textMenuOpen}
                  <div class="search-menu open">
                    <button class="menu-item" onclick={() => { textMenuOpen = false; void onRunOcr(true); }}>📋 {t("cmd.ocr")}</button>
                    <button class="menu-item" onclick={() => { textMenuOpen = false; void onOcrSelect(); }}>🔤 Select words</button>
                    <button class="menu-item" onclick={() => { textMenuOpen = false; void openOcrPanel(); }}>⚙️ {t("ocr.preprocess")} / CSV</button>
                    <button class="menu-item" onclick={() => { textMenuOpen = false; void onOcrSearchText(); }}>🔎 {t("common.search")}</button>
                  </div>
                {/if}
              </div>
            {:else if itemId === "translate"}
              <div class="search-dropdown">
                <button
                  class="chip"
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    translateMenuOpen = !translateMenuOpen;
                    searchMenuOpen = false;
                    textMenuOpen = false;
                  }}
                >
                  {t("translate.title")} <span class="caret">▾</span>
                </button>
                {#if translateMenuOpen}
                  <div class="search-menu open">
                    <button class="menu-item" onclick={() => { translateMenuOpen = false; void onOcrTranslate(); }}>📝 {t("cmd.translateText")}</button>
                    <button class="menu-item" onclick={() => { translateMenuOpen = false; void onOcrTranslateImage(); }}>🖼️ {t("cmd.translateImage")}</button>
                    <button class="menu-item" onclick={() => { translateMenuOpen = false; void openTranslatePanel(); }}>🔊 {t("translate.bilingual")} / TTS</button>
                  </div>
                {/if}
              </div>
            {:else if itemId === "qr"}
              <button class="chip" class:primary={detectedKind === "qr"} onclick={onScanQr}>QR</button>
            {:else if itemId === "music"}
              <button class="chip" class:active={musicBusy} onclick={onMusic}>
                {musicBusy ? t("common.cancel") : t("music.identify")}
              </button>
            {:else if itemId === "copy"}
              <button class="chip" onclick={onCopyImage}>{t("common.copy")}</button>
            {:else if itemId === "save"}
              <button class="chip" onclick={onSaveImage}>{t("common.save")}</button>
            {:else if itemId === "annotate"}
              <button
                class="chip"
                class:active={activePanel === "annotate"}
                onclick={() => (activePanel = activePanel === "annotate" ? null : "annotate")}
              >
                {t("edit.annotate")}
              </button>
            {/if}
          {/each}

          <button
            class="chip"
            class:active={activePanel === "export"}
            onclick={() => (activePanel = activePanel === "export" ? null : "export")}
          >
            PDF/MD
          </button>
          <input
            class="mini-input"
            type="text"
            bind:value={saveCollectionName}
            placeholder={t("library.collections")}
            aria-label={t("library.collections")}
            style="width: 112px;"
          />
          <button class="chip" onclick={() => void onSaveToLibrary()}>{t("cmd.saveToLibrary")}</button>
          <button class="chip" onclick={() => (libraryDrawerOpen = true)}>{t("library.title")}</button>
          <button class="chip" class:active={askAiOpen} onclick={toggleAskAi}>Ask AI</button>
          <button class="chip" onclick={() => (commandPaletteOpen = true)} title="Ctrl+K">⌘K</button>
          <button class="chip close-chip" onclick={onCloseCrop} aria-label={t("common.close")} title="Esc">✕</button>
        </div>
      </div>
    {:else if mode === "text"}
      <TextOverlay
        words={overlaySession.ocrWords}
        imageDataUrl={overlaySession.croppedDataUrl ?? ""}
        onClose={onCloseCrop}
        onSearch={onOcrWordSearch}
        onWordsChange={(updated) => (overlaySession.ocrWords = updated)}
      />
    {:else}
      <LassoOverlay
        {onComplete}
        {onCancel}
        zoomEnabled={settings.overlayZoom}
        penEnabled={settings.overlayPenEnabled}
        strokeColor={accentColors.stroke}
        fillColor={accentColors.fill}
        sourceDataUrl={overlaySession.screenshotDataUrl ?? ""}
        minDiagonalPx={settings.lassoMinDiagonalPx}
      />

      <div class="capture-dock" onpointerdown={(e) => e.stopPropagation()}>
        {#if lastRegion}
          <button type="button" class="chip" onclick={() => void onRepeatLastRegion()}>
            {t("capture.repeatRegion")} ({formatDimensions(lastRegion.width, lastRegion.height)})
          </button>
        {/if}
        <button type="button" class="chip" onclick={() => void onDelayedCapture(3)}>
          {t("capture.delayed")} (3s)
        </button>
        <button type="button" class="chip" onclick={() => void onCaptureWindow()}>
          {t("capture.window")}
        </button>
        {#if monitors.length > 0}
          <div class="search-dropdown">
            <button
              type="button"
              class="chip"
              onclick={(e) => {
                e.stopPropagation();
                monitorMenuOpen = !monitorMenuOpen;
              }}
            >
              {t("capture.monitor")} ({monitors.length}) ▾
            </button>
            {#if monitorMenuOpen}
              <div class="search-menu open">
                {#each monitors as mon (mon.name)}
                  <button class="menu-item" onclick={() => void onCaptureMonitor(mon)}>
                    {mon.name} ({mon.width}×{mon.height})
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
        <button type="button" class="chip" onclick={() => importInputEl?.click()}>
          {t("recipes.importImage")}
        </button>
        <button type="button" class="chip" onclick={() => void pasteFromClipboardButton()}>
          {t("recipes.pasteClipboard")}
        </button>
        <select
          class="mini-input"
          bind:value={recurringIntervalSec}
          aria-label={t("recipes.recurringTimer")}
          onchange={() => {
            if (recurringTimerActive) startRecurringTimer();
          }}
        >
          <option value={2}>2s</option>
          <option value={5}>5s</option>
          <option value={10}>10s</option>
          <option value={30}>30s</option>
        </select>
        <button
          type="button"
          class="chip"
          class:active={recurringTimerActive}
          onclick={() => (recurringTimerActive ? stopRecurringTimer() : startRecurringTimer())}
        >
          {recurringTimerActive ? t("recipes.stopTimer") : t("recipes.recurringTimer")}
        </button>
        <button type="button" class="chip" onclick={() => (showDiagnostics = !showDiagnostics)}>
          {t("capture.diagnostics")}
        </button>
        <button type="button" class="chip" onclick={() => (libraryDrawerOpen = true)}>
          {t("library.title")}
        </button>
        <button type="button" class="chip" onclick={() => (commandPaletteOpen = true)}>
          ⌘K
        </button>
      </div>

      {#if recentFrames.items.length > 0}
        <div class="recent-strip" onpointerdown={(e) => e.stopPropagation()}>
          <span class="strip-label">{t("capture.recentFrames")}</span>
          {#each recentFrames.items.slice(0, 6) as frame (frame.id)}
            <button
              type="button"
              class="recent-thumb-btn"
              class:active={recentFrames.selectedId === frame.id}
              onclick={() => {
                void backend.selectRecentFrame(frame.id).then((url) => {
                  overlaySession.screenshotDataUrl = url;
                  recentFrames.selectedId = frame.id;
                });
              }}
            >
              <img src={frame.data_url} alt={`${frame.width}x${frame.height}`} />
            </button>
          {/each}
          {#if recentFrames.items.length >= 2}
            <button
              type="button"
              class="chip"
              onclick={() => {
                const a = recentFrames.items[0]!;
                const b = recentFrames.items[1]!;
                setCompareFrames(b.data_url, a.data_url, `#${b.id}`, `#${a.id}`);
              }}
            >
              {t("capture.compareFrames")}
            </button>
          {/if}
        </div>
      {/if}
    {/if}

    {#if pendingReviewAction}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="modal-backdrop" onpointerdown={(e) => e.stopPropagation()}>
        <div class="modal-card" role="dialog" aria-modal="true" aria-label={t("edit.reviewBeforeSend")}>
          <h3>{t("edit.reviewBeforeSend")}</h3>
          <img class="review-img" src={pendingReviewAction.previewUrl} alt={t("edit.reviewBeforeSend")} />
          <div class="drawer-row">
            <button type="button" class="chip" onclick={() => (pendingReviewAction = null)}>{t("common.cancel")}</button>
            <button type="button" class="chip primary" onclick={() => void pendingReviewAction?.onConfirm()}>
              {t("common.confirm")}: {pendingReviewAction.label}
            </button>
          </div>
        </div>
      </div>
    {/if}

    {#if pendingVisualConfirm}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="modal-backdrop" onpointerdown={(e) => e.stopPropagation()}>
        <div class="modal-card" role="dialog" aria-modal="true">
          <h3>{t("search.providerConfirm", { provider: pendingVisualConfirm.providerId })}</h3>
          <div class="drawer-row">
            <button type="button" class="chip" onclick={() => (pendingVisualConfirm = null)}>{t("common.cancel")}</button>
            <button
              type="button"
              class="chip primary"
              onclick={() => {
                const p = pendingVisualConfirm!;
                pendingVisualConfirm = null;
                void executeVisualSearch(p.providerId, p.b64, true);
              }}
            >
              {t("common.confirm")}
            </button>
          </div>
        </div>
      </div>
    {/if}

    {#if compareFrame.active && compareFrame.leftDataUrl && compareFrame.rightDataUrl}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="modal-backdrop" onpointerdown={(e) => e.stopPropagation()}>
        <div class="modal-card wide" role="dialog" aria-modal="true" aria-label={t("capture.compareFrames")}>
          <div class="result-heading">
            <h3>{t("capture.compareFrames")}</h3>
            <button type="button" class="chip" onclick={clearCompareFrames}>{t("common.close")}</button>
          </div>
          <div class="compare-wrapper">
            <img class="crop-preview" src={compareFrame.rightDataUrl} alt={compareFrame.rightLabel} />
            <div class="compare-left" style="width: {compareFrame.splitPercent}%;">
              <img class="crop-preview" src={compareFrame.leftDataUrl} alt={compareFrame.leftLabel} />
            </div>
          </div>
          <input type="range" min="0" max="100" bind:value={compareFrame.splitPercent} />
        </div>
      </div>
    {/if}

    {#if mode !== null}
      <div class="sr-only" aria-live={a11yAnnouncement.politeness} aria-atomic="true" data-seq={a11yAnnouncement.seq}>
        {a11yAnnouncement.message}
      </div>
    {/if}

    {#if !settings.onboardingCompleted}
      <Onboarding onDone={finishOnboarding} />
    {/if}

    <CommandPalette
      open={commandPaletteOpen}
      context={commandContext}
      recipes={settings.recipes.length > 0 ? settings.recipes : DEFAULT_RECIPES}
      onClose={() => (commandPaletteOpen = false)}
    />

    <LibraryDrawer
      open={libraryDrawerOpen}
      currentImageBase64={overlaySession.croppedDataUrl?.split(",")[1] ?? null}
      onClose={() => (libraryDrawerOpen = false)}
      onReopenInEditor={onReopenLibraryItem}
      onSaveCurrent={(col) => onSaveToLibrary(col)}
    />
  </div>
{/if}

{#if toast.visible}
  <div class="toast" class:error={toast.isError}>{toast.message}</div>
{/if}

<style>
  .overlay-container {
    position: fixed;
    inset: 0;
    cursor: crosshair;
    font-size: calc(13px * var(--zf-ui-scale, 1));
  }
  .backdrop {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    user-select: none;
    pointer-events: none;
    z-index: 0;
  }
  .dim {
    position: fixed;
    inset: 0;
    background: rgba(20, 20, 20, 0.45);
    pointer-events: none;
    z-index: 1;
  }
  .diag-banner {
    position: fixed;
    top: 56px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 42;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    background: rgba(127, 29, 29, 0.94);
    color: #fef2f2;
    border: 1px solid rgba(255, 255, 255, 0.25);
  }
  .countdown-badge,
  .timer-pill {
    position: fixed;
    top: 56px;
    right: 18px;
    z-index: 42;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    background: rgba(20, 22, 28, 0.92);
    color: #f8fafc;
    border: 1px solid var(--zf-accent, #4285f4);
  }
  .capture-dock {
    position: fixed;
    bottom: 58px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 36;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    padding: 6px 10px;
    border-radius: 999px;
    background: rgba(20, 20, 24, 0.88);
    border: 1px solid rgba(255, 255, 255, 0.16);
    max-width: 94vw;
  }
  .recent-strip {
    position: fixed;
    bottom: 12px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 36;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 12px;
    background: rgba(18, 20, 24, 0.88);
    border: 1px solid rgba(255, 255, 255, 0.14);
  }
  .strip-label {
    font-size: 0.82em;
    color: #cbd5e1;
  }
  .recent-thumb-btn {
    padding: 0;
    border: 2px solid transparent;
    border-radius: 6px;
    background: transparent;
    cursor: pointer;
    overflow: hidden;
  }
  .recent-thumb-btn.active {
    border-color: var(--zf-accent, #4285f4);
  }
  .recent-thumb-btn img {
    display: block;
    width: 48px;
    height: 30px;
    object-fit: cover;
  }
  .crop-panel {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    cursor: default;
    padding: 12px;
  }
  .preview-stage,
  .compare-wrapper {
    position: relative;
    display: inline-block;
    max-width: 66vw;
    max-height: 54vh;
  }
  .crop-preview {
    display: block;
    max-width: 66vw;
    max-height: 54vh;
    border-radius: 10px;
    border: 1.5px solid color-mix(in srgb, var(--zf-accent, #4285f4) 75%, transparent);
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.7);
  }
  .annotation-layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    border-radius: 10px;
  }
  .annotation-layer.interactive {
    pointer-events: auto;
    cursor: crosshair;
  }
  .compare-stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }
  .compare-left {
    position: absolute;
    inset: 0 auto 0 0;
    overflow: hidden;
  }
  .compare-tag {
    position: absolute;
    top: 8px;
    padding: 2px 8px;
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.7);
    color: #fff;
    font-size: 0.78em;
  }
  .compare-tag.left {
    left: 8px;
  }
  .compare-tag.right {
    right: 8px;
  }
  .translated-blocks-layer {
    position: absolute;
    inset: 8px;
    background: rgba(16, 18, 24, 0.9);
    border-radius: 8px;
    padding: 10px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: #f8fafc;
  }
  .translated-block-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .translated-block-item input {
    padding: 4px 8px;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    background: rgba(0, 0, 0, 0.45);
    color: #fff;
  }
  .drawer-card,
  .result-card {
    width: min(86vw, 820px);
    max-height: 26vh;
    overflow: auto;
    padding: 10px 14px;
    border: 1px solid rgba(255, 255, 255, 0.24);
    border-radius: 12px;
    background: rgba(24, 25, 30, 0.95);
    color: #f2f2f4;
    box-shadow: 0 8px 28px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .high-contrast .drawer-card,
  .high-contrast .crop-toolbar,
  .high-contrast .capture-dock,
  .high-contrast .modal-card {
    background: #000000;
    color: #ffffff;
    border: 2px solid #ffffff;
  }
  .drawer-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .mini-input {
    padding: 5px 8px;
    border-radius: 7px;
    border: 1px solid rgba(255, 255, 255, 0.22);
    background: rgba(0, 0, 0, 0.35);
    color: inherit;
    font-size: 0.9em;
  }
  .flex-1 {
    flex: 1;
    min-width: 140px;
  }
  .inline-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 0.9em;
  }
  .mini-badge {
    font-size: 0.78em;
    padding: 2px 7px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.12);
  }
  .mini-pre {
    margin: 0;
    padding: 8px;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.45);
    font-size: 0.85em;
    overflow: auto;
  }
  .order-list,
  .bilingual-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .bilingual-list {
    flex-direction: column;
  }
  .bilingual-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 4px 6px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.06);
  }
  .order-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 7px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
  }
  .order-chip button {
    border: 0;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  .disclosure-badge {
    font-size: 0.84em;
    padding: 5px 8px;
    border-radius: 8px;
    background: rgba(59, 130, 246, 0.16);
    border: 1px solid rgba(59, 130, 246, 0.4);
  }
  .qr-gen-img {
    width: 132px;
    height: 132px;
    border-radius: 8px;
    background: #fff;
    padding: 4px;
  }
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 115;
    background: rgba(8, 10, 14, 0.72);
    display: grid;
    place-items: center;
  }
  .modal-card {
    max-width: min(520px, 92vw);
    padding: 16px;
    border-radius: 14px;
    background: rgba(24, 25, 30, 0.98);
    color: #f4f4f5;
    border: 1px solid rgba(255, 255, 255, 0.2);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .modal-card.wide {
    max-width: min(820px, 94vw);
  }
  .review-img {
    max-width: 100%;
    max-height: 46vh;
    object-fit: contain;
    border-radius: 8px;
  }
  .result-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .result-heading h2,
  .modal-card h3 {
    margin: 0;
    font-size: 1.08em;
  }
  .result-card p {
    margin: 4px 0 0;
    white-space: pre-wrap;
    line-height: 1.45;
  }
  .result-close {
    border: 0;
    background: transparent;
    color: inherit;
    font-size: 20px;
    line-height: 1;
    cursor: pointer;
  }
  .ask-ai-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 14px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--zf-accent, #4285f4) 55%, rgba(255, 255, 255, 0.25));
    background: rgba(24, 24, 28, 0.92);
    width: min(440px, 82vw);
  }
  .ask-ai-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: #f2f2f4;
    font: 1em system-ui, sans-serif;
    outline: none;
  }
  .crop-toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 999px;
    background: rgba(20, 20, 24, 0.88);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    max-width: min(94vw, 960px);
  }
  .chip {
    padding: 6px 11px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.18);
    background: rgba(36, 36, 40, 0.9);
    color: #f2f2f4;
    font-size: 0.92em;
    line-height: 1.2;
    white-space: nowrap;
    cursor: pointer;
  }
  .close-chip {
    padding: 6px 10px;
    color: rgba(242, 242, 244, 0.78);
  }
  .chip:hover {
    background: rgba(60, 60, 64, 0.9);
  }
  .chip:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .chip.active {
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 24%, rgba(30, 30, 32, 0.9));
    border-color: var(--zf-accent, #4285f4);
  }
  .chip.primary {
    background: var(--zf-accent, #4285f4);
    border-color: var(--zf-accent, #4285f4);
    color: white;
  }
  .search-dropdown {
    position: relative;
    display: inline-flex;
    align-items: center;
  }
  .search-menu {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 0;
    background: rgba(24, 24, 28, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 10px;
    padding: 6px;
    min-width: 190px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.65);
    z-index: 100;
  }
  .menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px 11px;
    border: none;
    background: transparent;
    color: #f2f2f4;
    font: 0.95em system-ui, sans-serif;
    text-align: left;
    border-radius: 6px;
    cursor: pointer;
  }
  .menu-item:hover {
    background: rgba(60, 60, 64, 0.9);
  }
  .toast {
    position: fixed;
    bottom: 32px;
    left: 50%;
    transform: translateX(-50%);
    padding: 10px 18px;
    border-radius: 8px;
    background: rgba(30, 30, 30, 0.92);
    color: #eee;
    font: 14px system-ui, sans-serif;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.4);
    z-index: 140;
  }
  .toast.error {
    background: rgba(80, 20, 20, 0.92);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
  .reduced-motion * {
    transition: none !important;
    animation: none !important;
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-accent, #4285f4);
    outline-offset: 2px;
  }
</style>
