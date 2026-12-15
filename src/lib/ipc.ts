// Typed bridge to the Rust backend. One file so the surface stays visible.

import { invoke } from "@tauri-apps/api/core";
import { listen, emit } from "@tauri-apps/api/event";
import type { Point } from "./overlay/lasso.ts";

export type { Point };

export interface SelectionBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface SearchResult {
  provider: "tracemoe" | "yandex" | "lens" | "pinterest";
  url?: string;
  payload?: unknown;
}

export interface OcrWordPayload {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
  confidence?: number;
}

export interface OcrDocumentPayload {
  words: OcrWordPayload[];
  language_tag: string;
}

export interface OcrLanguageCatalog {
  installed: string[];
  search_dirs: string[];
  install_guidance: string;
}

export interface LastRegion {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface MonitorInfo {
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  scale_factor: number;
  primary: boolean;
}

export interface CaptureDiagnostics {
  backend: string;
  session_type: string;
  portal_available: boolean;
  last_error: string | null;
}

export interface RecentFrameSummary {
  id: number;
  timestamp_ms: number;
  source: string;
  width: number;
  height: number;
  data_url: string;
}

export interface RedactionRect {
  x: number;
  y: number;
  width: number;
  height: number;
  color?: [number, number, number, number] | null;
}

export interface PiiMatch {
  kind: string;
  value: string;
  start: number;
  end: number;
}

export type ImageExportFormat = "png" | "jpeg" | "webp";

export interface EncodedImage {
  data_base64: string;
  format: string;
  mime_type: string;
  width: number;
  height: number;
  fallback_note: string | null;
}

export interface OcrPreprocessOptions {
  contrast?: number;
  threshold?: number | null;
  auto_otsu?: boolean;
  invert?: boolean;
  deskew?: boolean;
}

export interface OcrPreprocessResult {
  image_base64: string;
  estimated_skew_deg: number;
  applied_threshold: number | null;
}

export interface PdfTextItem {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PdfPageInput {
  image_base64: string;
  words?: PdfTextItem[];
}

export interface TranslatedSegment {
  original: string;
  translated: string;
  glossary_applied: boolean;
  from_memory: boolean;
}

export interface GlossaryEntry {
  source: string;
  target: string;
  lang_pair: string;
}

export interface TmEntry {
  source_text: string;
  target_text: string;
  source_lang: string;
  target_lang: string;
}

export interface AppLanguageRule {
  app_name: string;
  target_lang: string;
}

export interface TranslatedOverlayBlock {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  original_text: string;
  translated_text: string;
  source_lang: string;
  target_lang: string;
  is_edited: boolean;
}

export interface OfflineTranslationStatus {
  available: boolean;
  provider: string | null;
  libretranslate_local_reachable: boolean;
  libretranslate_url: string;
  argos_translate_available: boolean;
  trans_cli_available: boolean;
  details: string;
}

export interface TtsVoice {
  name: string;
  language: string;
  gender: string;
  backend: string;
}

export interface VisualSearchOptions {
  contextText?: string | null;
  selfHostedUrl?: string | null;
  blockedProviders?: string[];
  confirmProviders?: string[];
  confirmed?: boolean;
}

export interface SharingDisclosure {
  actionId: string;
  destinationHost: string;
  dataType: string;
  intermediaries: string[];
  localOnly: boolean;
  summary: string;
}

export interface LibrarySettings {
  enabled: boolean;
  customDir: string | null;
  maxDays: number;
  maxMb: number;
  trashRetentionDays: number;
}

export interface LibraryItem {
  id: string;
  createdAt: number;
  imagePath: string;
  ocrText: string;
  tags: string[];
  collectionId: string | null;
  sortOrder: number;
  favorite: boolean;
  contentHash: string;
  dhash: number;
  trashedAt?: number | null;
}

export interface SaveCaptureResult {
  item: LibraryItem;
  duplicateOf: string | null;
  isDuplicate: boolean;
}

export interface SimilarCaptureMatch {
  item: LibraryItem;
  distance: number;
}

export interface RetentionReport {
  removedByAge: number;
  removedBySize: number;
  remainingCount: number;
  remainingBytes: number;
}

export interface RestoreReport {
  restoredCount: number;
  skippedCount: number;
}

export interface LoadedLibraryImage {
  item: LibraryItem;
  imageBase64: string;
  mimeType: string;
}

export interface MarkdownExportResult {
  markdownPath: string;
  attachmentPath: string;
  relativeLink: string;
}

export interface SyncConflictReport {
  libraryDir: string;
  hasConflicts: boolean;
  conflictFiles: string[];
  missingImages: string[];
  duplicateIds: string[];
}

export interface BatchItemError {
  id: string;
  error: string;
}

export interface BatchExportResult {
  exportedPaths: string[];
  errors: BatchItemError[];
}

export interface BatchOcrFileResult {
  path: string;
  text: string | null;
  error: string | null;
}

export interface BatchOcrResult {
  total: number;
  succeeded: number;
  failed: number;
  cancelled: boolean;
  results: BatchOcrFileResult[];
}

export interface QrContent {
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export type StructuredQrPreview =
  | { kind: "url"; url: string; domain: string }
  | { kind: "wifi"; ssid: string; encryption: string; password: string | null; hidden: boolean }
  | {
      kind: "vCard";
      fullName: string | null;
      organization: string | null;
      phone: string | null;
      email: string | null;
      url: string | null;
    }
  | {
      kind: "calendarEvent";
      summary: string | null;
      start: string | null;
      end: string | null;
      location: string | null;
      description: string | null;
    }
  | { kind: "plainText"; text: string };

export interface DetectedCode {
  text: string;
  format: string;
  x: number;
  y: number;
  width: number;
  height: number;
  preview: StructuredQrPreview;
}

export interface AudioSource {
  id: string;
  name: string;
  description: string;
  isMonitor: boolean;
}

export interface MusicHistoryEntry {
  title: string;
  artist: string;
  album: string | null;
  cover_url: string | null;
  shazam_url: string | null;
  timestamp: number;
  favorite: boolean;
  tags: string[];
}

export interface ShortcutDiagnostic {
  gesture: string;
  normalized: string;
  valid: boolean;
  hasConflict: boolean;
  severity: string;
  message: string;
}

export interface DbusActionInfo {
  name: string;
  title: string;
  description: string;
  eventName: string;
}

export interface DbusActionResult {
  action: string;
  eventName: string;
  accepted: boolean;
  message: string;
}

export const backend = {
  // Settings & profiles
  getSettings: () => invoke<Record<string, unknown>>("get_settings"),
  setSettings: (patch: Record<string, unknown>) => invoke<void>("set_settings", { patch }),
  exportProfileJson: (profileName: string) =>
    invoke<string>("export_profile_json", { profileName }),
  importProfileJson: (json: string) =>
    invoke<Record<string, unknown>>("import_profile_json", { json }),

  // Overlay lifecycle & app control
  startOverlay: () => invoke<void>("start_overlay"),
  closeOverlay: () => invoke<void>("close_overlay"),
  toggleOverlay: () => invoke<void>("toggle_overlay"),
  openSettings: () => invoke<void>("open_settings"),
  openMusic: () => invoke<void>("open_music"),
  quitApp: () => invoke<void>("quit_app"),
  showToast: (message: string, isError = false) =>
    invoke<void>("show_toast", { message, isError }),
  debugLog: (message: string) => invoke<void>("debug_log", { message }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),

  // Capture & region selection
  grabFrame: (interactive = false) => invoke<string>("grab_frame", { interactive }),
  grabFrameDelayed: (delayMs: number, interactive = false) =>
    invoke<string>("grab_frame_delayed", { delayMs, interactive }),
  grabWindowPortal: () => invoke<string>("grab_window_portal"),
  getPendingFrame: () => invoke<string | null>("get_pending_frame"),
  cropSelection: (polygon: Point[]) => invoke<string>("crop_selection", { polygon }),
  getLastRegion: () => invoke<LastRegion | null>("get_last_region"),
  setLastRegion: (region: LastRegion) => invoke<void>("set_last_region", { region }),
  cropLastRegion: () => invoke<string>("crop_last_region"),
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  getCaptureDiagnostics: () => invoke<CaptureDiagnostics>("get_capture_diagnostics"),
  reconnectCaptureBackend: () => invoke<CaptureDiagnostics>("reconnect_capture_backend"),
  getRecentFrames: () => invoke<RecentFrameSummary[]>("get_recent_frames"),
  selectRecentFrame: (id: number) => invoke<string>("select_recent_frame", { id }),

  // Image ops & export
  copyImage: (jpegBase64: string) => invoke<boolean>("copy_image", { jpegBase64 }),
  saveImage: (jpegBase64: string) => invoke<string | null>("save_image", { jpegBase64 }),
  saveExportFile: (
    dataBase64: string,
    defaultFilename: string,
    filterName: string,
    extensions: string[]
  ) =>
    invoke<string | null>("save_export_file", {
      dataBase64,
      defaultFilename,
      filterName,
      extensions,
    }),
  applyOpaqueMasks: (imageBase64: string, rects: RedactionRect[]) =>
    invoke<string>("apply_opaque_masks", { imageBase64, rects }),
  detectPiiPatterns: (text: string) =>
    invoke<PiiMatch[]>("detect_pii_patterns", { text }),
  transformImage: (
    imageBase64: string,
    rotateDeg: number,
    flipH = false,
    flipV = false
  ) => invoke<string>("transform_image", { imageBase64, rotateDeg, flipH, flipV }),
  encodeImageFormat: (
    imageBase64: string,
    format: ImageExportFormat,
    quality?: number
  ) => invoke<EncodedImage>("encode_image_format", { imageBase64, format, quality }),
  formatFilenameTemplate: (
    template: string,
    width: number,
    height: number,
    counter: number
  ) => invoke<string>("format_filename_template", { template, width, height, counter }),
  preprocessForOcr: (imageBase64: string, options: OcrPreprocessOptions) =>
    invoke<OcrPreprocessResult>("preprocess_for_ocr", { imageBase64, options }),
  warpPerspective: (
    imageBase64: string,
    corners: [[number, number], [number, number], [number, number], [number, number]],
    outW: number,
    outH: number
  ) => invoke<string>("warp_perspective", { imageBase64, corners, outW, outH }),

  // PDF export
  exportImagePdf: (imageBase64: string, pageSize = "a4", marginPt = 24) =>
    invoke<string>("export_image_pdf_cmd", { imageBase64, pageSize, marginPt }),
  exportSearchablePdf: (imageBase64: string, words: PdfTextItem[]) =>
    invoke<string>("export_searchable_pdf_cmd", { imageBase64, words }),
  exportBilingualPdf: (imageBase64: string, segments: [string, string][]) =>
    invoke<string>("export_bilingual_pdf_cmd", { imageBase64, segments }),
  exportMultipagePdf: (pages: PdfPageInput[]) =>
    invoke<string>("export_multipage_pdf_cmd", { pages }),

  // OCR
  ocr: (pngBase64: string, langTag: string) =>
    invoke<OcrDocumentPayload>("ocr", { pngBase64, langTag }),
  listOcrLanguages: () => invoke<OcrLanguageCatalog>("list_ocr_languages"),
  extractTableDelimited: (words: OcrWordPayload[], delimiter = ",") =>
    invoke<string>("extract_table_delimited", { words, delimiter }),
  formatCodePreservingIndent: (words: OcrWordPayload[]) =>
    invoke<string>("format_code_preserving_indent", { words }),
  reorderOcrBlocks: (blocks: OcrWordPayload[], order: number[]) =>
    invoke<OcrWordPayload[]>("reorder_ocr_blocks", { blocks, order }),
  batchOcrFolder: (folderPath: string, langTag: string) =>
    invoke<BatchOcrResult>("batch_ocr_folder", { folderPath, langTag }),
  cancelBatchOcr: () => invoke<void>("cancel_batch_ocr"),

  // Translation & TTS
  translateText: (text: string, targetLang?: string, sourceLang?: string) =>
    invoke<{ translatedText: string }>("translate_text", { text, sourceLang, targetLang }),
  translateImage: (jpegBase64: string, targetLang: string) =>
    invoke<{ translatedPngBase64: string }>("translate_image", { jpegBase64, targetLang }),
  translateSegments: (segments: string[], targetLang?: string, sourceLang?: string) =>
    invoke<TranslatedSegment[]>("translate_segments", {
      segments,
      sourceLang,
      targetLang,
    }),
  loadGlossary: () => invoke<GlossaryEntry[]>("load_glossary"),
  saveGlossary: (entries: GlossaryEntry[]) =>
    invoke<void>("save_glossary", { entries }),
  lookupTm: (sourceText: string, sourceLang: string, targetLang: string) =>
    invoke<TmEntry | null>("lookup_tm", { sourceText, sourceLang, targetLang }),
  saveTm: (entry: TmEntry) => invoke<void>("save_tm", { entry }),
  checkOfflineTranslationStatus: () =>
    invoke<OfflineTranslationStatus>("check_offline_translation_status"),
  detectActiveAppName: () => invoke<string | null>("detect_active_app_name"),
  loadAppRules: () => invoke<AppLanguageRule[]>("load_app_rules"),
  saveAppRules: (rules: AppLanguageRule[]) =>
    invoke<void>("save_app_rules", { rules }),
  loadOverlayBlocks: () => invoke<TranslatedOverlayBlock[]>("load_overlay_blocks"),
  saveOverlayBlocks: (blocks: TranslatedOverlayBlock[]) =>
    invoke<void>("save_overlay_blocks", { blocks }),
  speakText: (text: string, lang?: string) =>
    invoke<string>("speak_text", { text, lang }),
  stopSpeaking: () => invoke<void>("stop_speaking"),
  listTtsVoices: () => invoke<TtsVoice[]>("list_tts_voices"),

  // Search & privacy policy
  searchVisual: (providerId: string, jpegBase64: string) =>
    invoke<unknown>("search_visual", { providerId, jpegBase64 }),
  searchVisualWithOptions: (
    providerId: string,
    jpegBase64: string,
    options: VisualSearchOptions
  ) => invoke<unknown>("search_visual_with_options", { providerId, jpegBase64, options }),
  getSharingDisclosure: (actionId: string) =>
    invoke<SharingDisclosure>("get_sharing_disclosure", { actionId }),
  openSearch: (query: string, provider: string, engine: string) =>
    invoke<void>("open_search", { query, provider, engine }),
  previewSearchUrl: (
    engineId: string,
    query: string,
    customTemplate?: string,
    domainFilter?: string,
    exactPhrase = false
  ) =>
    invoke<string>("preview_search_url", {
      engineId,
      query,
      customTemplate,
      domainFilter,
      exactPhrase,
    }),
  openSearchAdvanced: (
    engineId: string,
    query: string,
    customTemplate?: string,
    domainFilter?: string,
    exactPhrase = false
  ) =>
    invoke<string>("open_search_advanced", {
      engineId,
      query,
      customTemplate,
      domainFilter,
      exactPhrase,
    }),
  openMultiSearch: (
    engineIds: string[],
    query: string,
    customTemplate?: string,
    domainFilter?: string,
    exactPhrase = false,
    confirmed = true
  ) =>
    invoke<string[]>("open_multi_search", {
      engineIds,
      query,
      customTemplate,
      domainFilter,
      exactPhrase,
      confirmed,
    }),
  askAiText: (query: string) =>
    invoke<string | { answer?: string; text?: string; url?: string } | null | undefined>(
      "ask_ai_text",
      { query }
    ),

  // Local library & folders
  getLibrarySettings: () => invoke<LibrarySettings>("get_library_settings"),
  setLibrarySettings: (settings: LibrarySettings) =>
    invoke<void>("set_library_settings", { settings }),
  saveCaptureToLibrary: (
    imageBase64: string,
    ocrText: string,
    tags: string[],
    collectionId?: string | null
  ) =>
    invoke<SaveCaptureResult>("save_capture_to_library", {
      imageBase64,
      ocrText,
      tags,
      collectionId,
    }),
  searchLibrary: (
    query?: string,
    tag?: string,
    collectionId?: string,
    favoritesOnly = false,
    includeTrash = false
  ) =>
    invoke<LibraryItem[]>("search_library", {
      query,
      tag,
      collectionId,
      favoritesOnly,
      includeTrash,
    }),
  tagLibraryItems: (ids: string[], addTags: string[], removeTags: string[]) =>
    invoke<LibraryItem[]>("tag_library_items", { ids, addTags, removeTags }),
  reorderCollection: (collectionId: string, orderedIds: string[]) =>
    invoke<LibraryItem[]>("reorder_collection", { collectionId, orderedIds }),
  toggleFavorite: (id: string) => invoke<LibraryItem>("toggle_favorite", { id }),
  moveToTrash: (ids: string[]) => invoke<LibraryItem[]>("move_to_trash", { ids }),
  restoreFromTrash: (ids: string[]) =>
    invoke<LibraryItem[]>("restore_from_trash", { ids }),
  applyRetentionPolicy: (maxDays: number, maxMb: number) =>
    invoke<RetentionReport>("apply_retention_policy", { maxDays, maxMb }),
  findSimilarCaptures: (imageBase64: string, maxDistance = 10) =>
    invoke<SimilarCaptureMatch[]>("find_similar_captures", {
      imageBase64,
      maxDistance,
    }),
  backupLibrary: (destPath: string) =>
    invoke<number>("backup_library", { destPath }),
  restoreLibrary: (srcPath: string) =>
    invoke<RestoreReport>("restore_library", { srcPath }),
  loadLibraryImage: (id: string) =>
    invoke<LoadedLibraryImage>("load_library_image", { id }),
  exportMarkdownNote: (
    destDir: string,
    title: string,
    imageBytes: number[],
    ocrText: string
  ) =>
    invoke<MarkdownExportResult>("export_markdown_note", {
      destDir,
      title,
      imageBytes,
      ocrText,
    }),
  saveToNamedFolder: (folderPath: string, filename: string, bytes: number[]) =>
    invoke<string>("save_to_named_folder", { folderPath, filename, bytes }),
  checkSyncConflicts: (libraryDir: string) =>
    invoke<SyncConflictReport>("check_sync_conflicts", { libraryDir }),
  batchExportLibrary: (
    ids: string[],
    destDir: string,
    format: ImageExportFormat | string,
    template?: string
  ) =>
    invoke<BatchExportResult>("batch_export_library", {
      ids,
      destDir,
      format,
      template,
    }),

  // QR & barcodes
  scanQr: (pngBase64: string) => invoke<QrContent | null>("scan_qr", { pngBase64 }),
  scanAllCodes: (pngBase64: string) =>
    invoke<DetectedCode[]>("scan_all_codes", { pngBase64 }),
  generateQrPng: (text: string, sizePx = 256) =>
    invoke<string>("generate_qr_png", { text, sizePx }),
  parseStructuredQr: (raw: string) =>
    invoke<StructuredQrPreview>("parse_structured_qr", { raw }),

  // Music
  getMusicHistory: () => invoke<MusicHistoryEntry[]>("get_music_history"),
  clearMusicHistory: () => invoke<void>("clear_music_history"),
  startMusicRecognition: () =>
    invoke<{ status: string; track?: unknown; recognition?: unknown; error?: string }>(
      "start_music_recognition"
    ),
  stopMusicRecognition: () => invoke<void>("stop_music_recognition"),
  recognizeMusicFile: (filePath: string) =>
    invoke<unknown>("recognize_music_file", { filePath }),
  listAudioSources: () => invoke<AudioSource[]>("list_audio_sources"),
  toggleMusicFavorite: (timestamp: number) =>
    invoke<MusicHistoryEntry[]>("toggle_music_favorite", { timestamp }),
  setMusicTags: (timestamp: number, tags: string[]) =>
    invoke<MusicHistoryEntry[]>("set_music_tags", { timestamp, tags }),
  exportMusicHistory: (format: "csv" | "m3u") =>
    invoke<string>("export_music_history", { format }),

  // System & shortcuts
  setHotkeysPaused: (paused: boolean) =>
    invoke<void>("set_hotkeys_paused", { paused }),
  setAutostart: (enabled: boolean) => invoke<void>("set_autostart", { enabled }),
  checkShortcutConflict: (gesture: string) =>
    invoke<ShortcutDiagnostic>("check_shortcut_conflict", { gesture }),
  listDbusActions: () => invoke<DbusActionInfo[]>("list_dbus_actions"),
  dispatchNamedAction: (name: string) =>
    invoke<DbusActionResult>("dispatch_named_action", { name }),
};

export const events = {
  onHotkey: (handler: () => void) => listen("zeroflow://hotkey", () => handler()),
  onHotkeysPaused: (handler: (paused: boolean) => void) =>
    listen<boolean>("zeroflow://hotkeys-paused", (e) => handler(e.payload)),
  onMusicResult: (handler: (payload: unknown) => void) =>
    listen("zeroflow://music-result", (e) => handler(e.payload)),
  onToast: (handler: (payload: { message: string; isError?: boolean }) => void) =>
    listen<{ message: string; isError?: boolean }>("zeroflow://toast", (e) => handler(e.payload)),
  onOverlayFrame: (handler: (dataUrl: string) => void) =>
    listen<string>("zeroflow://overlay-frame", (e) => handler(e.payload)),
  onOverlayToggle: (handler: (dataUrl: string) => void) =>
    listen<string>("zeroflow://toggle-overlay", (e) => handler(e.payload)),
};

export { emit };
