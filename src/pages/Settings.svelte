<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    accentCssValue,
    DEFAULT_TOOLBAR_ORDER,
    settings,
    type NamedFolder,
    type SettingsProfile,
  } from "../lib/stores/index.svelte.ts";
  import {
    backend,
    type AppLanguageRule,
    type BatchOcrResult,
    type CaptureDiagnostics,
    type GlossaryEntry,
    type LibrarySettings,
    type OcrLanguageCatalog,
    type OfflineTranslationStatus,
    type RestoreReport,
    type RetentionReport,
    type SharingDisclosure,
    type ShortcutDiagnostic,
    type SyncConflictReport,
    type TmEntry,
  } from "../lib/ipc.ts";
  import { getLocale, t, tp } from "../lib/i18n.ts";
  import {
    DEFAULT_QUICK_ACTIONS,
    DEFAULT_RECIPES,
    recipeProfileId,
    validateRecipe,
    type CaptureRecipe,
    type QuickActionBinding,
    type RecipeStepKind,
  } from "../lib/overlay/recipes.ts";
  import {
    buildAdvancedSearchUrl,
    textSearchEngines,
    type CustomSearchEngine,
  } from "../lib/search/text-search-engines.ts";
  import Onboarding from "../lib/overlay/Onboarding.svelte";

  let loaded = $state(false);
  let savedToast = $state(false);
  let saveError = $state<string | null>(null);
  let showOnboarding = $state(false);
  let recordingHotkey = $state(false);
  let hotkeyError = $state<string | null>(null);
  let saveTimer: ReturnType<typeof setTimeout> | undefined;

  // Capture & Diagnostics state
  let captureDiag = $state<CaptureDiagnostics | null>(null);
  let diagLoading = $state(false);
  let diagError = $state<string | null>(null);
  let filenamePreview = $state("");
  let autostartBusy = $state(false);
  let autostartError = $state<string | null>(null);

  // OCR & Translation state
  let ocrCatalog = $state<OcrLanguageCatalog | null>(null);
  let ocrCatalogLoading = $state(false);
  let ocrCatalogError = $state<string | null>(null);

  let glossary = $state<GlossaryEntry[]>([]);
  let newGlossarySource = $state("");
  let newGlossaryTarget = $state("");
  let newGlossaryPair = $state("en->pt");
  let glossaryStatus = $state<string | null>(null);

  let tmSource = $state("");
  let tmTarget = $state("");
  let tmSourceLang = $state("en");
  let tmTargetLang = $state("pt");
  let tmResult = $state<TmEntry | null>(null);
  let tmStatus = $state<string | null>(null);

  let offlineStatus = $state<OfflineTranslationStatus | null>(null);
  let offlineChecking = $state(false);
  let offlineError = $state<string | null>(null);

  let appRules = $state<AppLanguageRule[]>([]);
  let newRuleApp = $state("");
  let newRuleLang = $state("pt");
  let appRuleStatus = $state<string | null>(null);

  // Search & Privacy state
  let newEngineName = $state("");
  let newEngineTemplate = $state("");
  let searchPreviewQuery = $state("zeroflow linux");
  let disclosureActionId = $state("googlelens");
  let disclosure = $state<SharingDisclosure | null>(null);
  let disclosureError = $state<string | null>(null);

  // Local Library & Folders state
  let librarySettings = $state<LibrarySettings>({
    enabled: false,
    customDir: null,
    maxDays: 30,
    maxMb: 500,
    trashRetentionDays: 7,
  });
  let retentionReport = $state<RetentionReport | null>(null);
  let libraryStatus = $state<string | null>(null);
  let backupDestPath = $state("zeroflow-library-backup.json");
  let restoreSrcPath = $state("zeroflow-library-backup.json");
  let restoreReport = $state<RestoreReport | null>(null);
  let newFolderName = $state("");
  let newFolderPath = $state("");
  let syncConflicts = $state<SyncConflictReport | null>(null);
  let syncChecking = $state(false);
  let batchOcrDir = $state("");
  let batchOcrLang = $state("");
  let batchOcrBusy = $state(false);
  let batchOcrResult = $state<BatchOcrResult | null>(null);
  let batchOcrError = $state<string | null>(null);

  // Workflows & Profiles state
  let newQaLabel = $state("");
  let newQaShortcut = $state("");
  let newQaAction = $state("copy_image");

  let newRecipeName = $state("");
  let newRecipeSteps = $state("capture_region, ocr, copy_text");
  let newRecipeShortcut = $state("");
  let newRecipeProfile = $state("default");
  let recipeError = $state<string | null>(null);

  let newProfileName = $state("");
  let exportedProfileJson = $state("");
  let importProfileText = $state("");
  let profileStatus = $state<string | null>(null);
  let toolbarLayoutOrder = $state<string[]>([...DEFAULT_TOOLBAR_ORDER]);

  // Accessibility & Shortcuts state
  let shortcutDiag = $state<ShortcutDiagnostic | null>(null);
  let shortcutChecking = $state(false);

  let accentCss = $derived(accentCssValue(settings.useSystemAccent));
  let isPt = $derived(getLocale() === "pt-BR");

  function msg(enText: string, ptText: string): string {
    return isPt ? ptText : enText;
  }

  $effect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.style.setProperty("--zf-accent", accentCss);
    }
  });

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

  const visualProviders = [
    { id: "googlelens", name: "Google Lens" },
    { id: "yandeximages", name: "Yandex Images" },
    { id: "tracemoe", name: "trace.moe" },
    { id: "pinterest", name: "Pinterest" },
    { id: "selfhosted", name: "Self-hosted" },
  ];

  const disclosureActions = [
    "googlelens",
    "yandeximages",
    "pinterest",
    "tracemoe",
    "selfhosted",
    "translate_image",
    "translate_text",
  ];

  const availableRecipeSteps: RecipeStepKind[] = [
    "capture_region",
    "capture_last_region",
    "capture_fullscreen",
    "capture_window",
    "apply_pii_masks",
    "ocr",
    "ocr_table",
    "ocr_code",
    "translate_text",
    "translate_image",
    "scan_qr",
    "copy_text",
    "copy_image",
    "save_image",
    "save_to_folder",
    "save_to_library",
    "export_pdf",
    "export_markdown",
    "search_visual",
    "search_text",
    "tts_speak",
  ];

  const allTextEngines = $derived([
    { id: "matchimagesearch", name: msg("Match image search", "Combinar com busca visual") },
    ...textSearchEngines.map((e) => ({ id: e.id, name: e.name })),
    ...settings.customSearchEngines.map((e) => ({ id: e.id, name: `${e.name} (${t("search.customEngine")})` })),
  ]);

  const previewSearchUrlValue = $derived(
    buildAdvancedSearchUrl(settings.textSearchEngineId, searchPreviewQuery, {
      customEngines: settings.customSearchEngines,
    })
  );

  const profileNames = $derived.by(() => {
    const names = new Set<string>(["default", "work", "study"]);
    if (settings.activeProfile.trim()) names.add(settings.activeProfile.trim());
    for (const p of settings.profiles) {
      if (p.name.trim()) names.add(p.name.trim());
    }
    return [...names];
  });

  function cloneQuickActions(items: readonly QuickActionBinding[]): QuickActionBinding[] {
    return items.map((item) => ({ ...item }));
  }

  function cloneRecipes(items: readonly CaptureRecipe[]): CaptureRecipe[] {
    return items.map((item) => ({
      ...item,
      steps: [...item.steps],
      profileId: recipeProfileId(item),
      profile: recipeProfileId(item),
      shortcut: item.shortcut ?? "",
      enabled: item.enabled !== false,
    }));
  }

  function normalizeLoadedSettings(data: Record<string, unknown>) {
    Object.assign(settings, data);
    if (
      !data.translationTargetLanguage &&
      typeof data.targetLang === "string" &&
      data.targetLang
    ) {
      const short = data.targetLang.split("-")[0]?.toLowerCase() ?? "";
      if (translationLanguages.some((l) => l.code === short)) {
        settings.translationTargetLanguage = short;
      }
    }
    if (!Array.isArray(settings.toolbarOrder) || settings.toolbarOrder.length === 0) {
      settings.toolbarOrder = [...DEFAULT_TOOLBAR_ORDER];
    }
    syncToolbarLayoutFromSettings();
    if (!Array.isArray(settings.quickActions) || settings.quickActions.length === 0) {
      settings.quickActions = cloneQuickActions(DEFAULT_QUICK_ACTIONS);
    }
    if (!Array.isArray(settings.recipes) || settings.recipes.length === 0) {
      settings.recipes = cloneRecipes(DEFAULT_RECIPES);
    } else {
      settings.recipes = cloneRecipes(settings.recipes);
    }
    if (!Array.isArray(settings.customSearchEngines)) settings.customSearchEngines = [];
    if (!Array.isArray(settings.blockedProviders)) settings.blockedProviders = [];
    if (!Array.isArray(settings.confirmProviders)) settings.confirmProviders = [];
    if (!Array.isArray(settings.namedFolders)) settings.namedFolders = [];
    if (!Array.isArray(settings.profiles)) settings.profiles = [];
    if (!settings.perAppLanguages || typeof settings.perAppLanguages !== "object") {
      settings.perAppLanguages = {};
    }
  }

  async function refreshFilenamePreview() {
    const tpl = settings.filenameTemplate?.trim() || "{date}_{time}_{width}x{height}_{counter}";
    try {
      filenamePreview = await backend.formatFilenameTemplate(tpl, 1280, 720, 1);
    } catch {
      filenamePreview = tpl
        .replaceAll("{date}", "2026-12-14")
        .replaceAll("{time}", "120000")
        .replaceAll("{width}", "1280")
        .replaceAll("{height}", "720")
        .replaceAll("{counter}", "1");
    }
  }

  async function refreshDiagnostics() {
    diagLoading = true;
    diagError = null;
    try {
      captureDiag = await backend.getCaptureDiagnostics();
    } catch (err) {
      diagError = String(err);
    } finally {
      diagLoading = false;
    }
  }

  async function reconnectDiagnostics() {
    diagLoading = true;
    diagError = null;
    try {
      captureDiag = await backend.reconnectCaptureBackend();
    } catch (err) {
      diagError = String(err);
    } finally {
      diagLoading = false;
    }
  }

  async function loadOcrCatalog() {
    ocrCatalogLoading = true;
    ocrCatalogError = null;
    try {
      ocrCatalog = await backend.listOcrLanguages();
    } catch (err) {
      ocrCatalogError = String(err);
    } finally {
      ocrCatalogLoading = false;
    }
  }

  async function checkOfflineStatus() {
    offlineChecking = true;
    offlineError = null;
    try {
      offlineStatus = await backend.checkOfflineTranslationStatus();
    } catch (err) {
      offlineError = String(err);
    } finally {
      offlineChecking = false;
    }
  }

  async function loadDisclosure(actionId: string) {
    disclosureError = null;
    try {
      disclosure = await backend.getSharingDisclosure(actionId);
    } catch (err) {
      disclosureError = String(err);
    }
  }

  async function runShortcutCheck(gesture = settings.hotkeyGesture) {
    shortcutChecking = true;
    try {
      shortcutDiag = await backend.checkShortcutConflict(gesture);
    } catch (err) {
      shortcutDiag = {
        gesture,
        normalized: "",
        valid: false,
        hasConflict: true,
        severity: "error",
        message: String(err),
      };
    } finally {
      shortcutChecking = false;
    }
  }

  onMount(() => {
    void (async () => {
      try {
        const data = await backend.getSettings();
        normalizeLoadedSettings(data);
      } catch {
        // Keep store defaults if backend unavailable.
      } finally {
        loaded = true;
      }

      batchOcrLang = settings.ocrLanguageTag || "eng";

      await Promise.allSettled([
        refreshDiagnostics(),
        refreshFilenamePreview(),
        loadOcrCatalog(),
        backend.loadGlossary().then((g) => (glossary = g)),
        backend.loadAppRules().then((r) => (appRules = r)),
        checkOfflineStatus(),
        loadDisclosure(disclosureActionId),
        backend.getLibrarySettings().then((ls) => {
          librarySettings = ls;
          settings.libraryEnabled = ls.enabled;
          settings.libraryRetentionDays = ls.maxDays;
          settings.libraryMaxMb = ls.maxMb;
          if (ls.customDir) settings.libraryPath = ls.customDir;
        }),
        runShortcutCheck(settings.hotkeyGesture),
      ]);
    })();
  });

  function save() {
    saveError = null;
    void backend
      .setSettings({ ...settings })
      .then(() => {
        savedToast = true;
        clearTimeout(saveTimer);
        saveTimer = setTimeout(() => (savedToast = false), 1500);
      })
      .catch((err) => {
        saveError = String(err);
      });
  }

  function finishOnboarding() {
    showOnboarding = false;
    settings.onboardingCompleted = true;
    save();
  }

  function onTranslationLanguageChange() {
    settings.targetLang = settings.translationTargetLanguage;
    save();
  }

  async function toggleAutostart(enabled: boolean) {
    settings.autostartEnabled = enabled;
    autostartBusy = true;
    autostartError = null;
    try {
      await backend.setAutostart(enabled);
      save();
    } catch (err) {
      autostartError = String(err);
    } finally {
      autostartBusy = false;
    }
  }

  async function toggleHotkeysPaused(paused: boolean) {
    settings.hotkeysPaused = paused;
    hotkeyError = null;
    try {
      await backend.setHotkeysPaused(paused);
    } catch (err) {
      hotkeyError = String(err);
    }
    save();
  }

  // OCR & Translation actions
  function toggleOcrLangChip(tag: string) {
    const current = settings.ocrLanguageTag
      .split("+")
      .map((s) => s.trim())
      .filter(Boolean);
    if (current.includes(tag)) {
      settings.ocrLanguageTag = current.filter((c) => c !== tag).join("+");
    } else {
      settings.ocrLanguageTag = [...current, tag].join("+");
    }
    save();
  }

  async function addGlossaryEntry() {
    const source = newGlossarySource.trim();
    const target = newGlossaryTarget.trim();
    const lang_pair = newGlossaryPair.trim() || "en->pt";
    if (!source || !target) return;
    glossary = [...glossary, { source, target, lang_pair }];
    newGlossarySource = "";
    newGlossaryTarget = "";
    await persistGlossary();
  }

  async function removeGlossaryEntry(index: number) {
    glossary = glossary.filter((_, i) => i !== index);
    await persistGlossary();
  }

  async function persistGlossary() {
    glossaryStatus = null;
    try {
      await backend.saveGlossary(glossary);
      glossaryStatus = t("settings.saved");
    } catch (err) {
      glossaryStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function lookupTranslationMemory() {
    const sourceText = tmSource.trim();
    if (!sourceText) return;
    tmStatus = null;
    try {
      tmResult = await backend.lookupTm(sourceText, tmSourceLang.trim(), tmTargetLang.trim());
      if (!tmResult) {
        tmStatus = msg("No match in local translation memory.", "Nenhuma entrada encontrada na memoria local.");
      }
    } catch (err) {
      tmStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function saveTranslationMemory() {
    const source_text = tmSource.trim();
    const target_text = tmTarget.trim();
    if (!source_text || !target_text) return;
    tmStatus = null;
    const entry: TmEntry = {
      source_text,
      target_text,
      source_lang: tmSourceLang.trim() || "en",
      target_lang: tmTargetLang.trim() || "pt",
    };
    try {
      await backend.saveTm(entry);
      tmResult = entry;
      tmStatus = t("settings.saved");
    } catch (err) {
      tmStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function detectActiveAppForRule() {
    appRuleStatus = null;
    try {
      const detected = await backend.detectActiveAppName();
      if (detected) {
        newRuleApp = detected;
      } else {
        appRuleStatus = msg("Could not detect active app.", "Nao foi possivel detectar o app ativo.");
      }
    } catch (err) {
      appRuleStatus = `${t("common.error")}: ${err}`;
    }
  }

  function syncPerAppMap(rules: AppLanguageRule[]) {
    const map: Record<string, string> = {};
    for (const rule of rules) {
      if (rule.app_name.trim()) map[rule.app_name.trim()] = rule.target_lang;
    }
    settings.perAppLanguages = map;
  }

  async function addAppRule() {
    const app_name = newRuleApp.trim();
    if (!app_name) return;
    const filtered = appRules.filter((r) => r.app_name.toLowerCase() !== app_name.toLowerCase());
    appRules = [...filtered, { app_name, target_lang: newRuleLang }];
    newRuleApp = "";
    await persistAppRules();
  }

  async function removeAppRule(index: number) {
    appRules = appRules.filter((_, i) => i !== index);
    await persistAppRules();
  }

  async function persistAppRules() {
    appRuleStatus = null;
    syncPerAppMap(appRules);
    try {
      await backend.saveAppRules(appRules);
      save();
      appRuleStatus = t("settings.saved");
    } catch (err) {
      appRuleStatus = `${t("common.error")}: ${err}`;
    }
  }

  // Search & Privacy actions
  function addCustomSearchEngine() {
    const name = newEngineName.trim();
    const urlTemplate = newEngineTemplate.trim();
    if (!name || !urlTemplate) return;
    const id = `custom-${name.toLowerCase().replace(/[^a-z0-9]+/g, "-")}-${Date.now().toString(36)}`;
    const next: CustomSearchEngine = { id, name, urlTemplate };
    settings.customSearchEngines = [...settings.customSearchEngines, next];
    newEngineName = "";
    newEngineTemplate = "";
    save();
  }

  function removeCustomSearchEngine(id: string) {
    settings.customSearchEngines = settings.customSearchEngines.filter((e) => e.id !== id);
    if (settings.textSearchEngineId === id) {
      settings.textSearchEngineId = "matchimagesearch";
    }
    save();
  }

  function getProviderPolicy(providerId: string): "allow" | "confirm" | "block" {
    if (settings.blockedProviders.includes(providerId)) return "block";
    if (settings.confirmProviders.includes(providerId)) return "confirm";
    return "allow";
  }

  function setProviderPolicy(providerId: string, policy: "allow" | "confirm" | "block") {
    settings.blockedProviders = settings.blockedProviders.filter((id) => id !== providerId);
    settings.confirmProviders = settings.confirmProviders.filter((id) => id !== providerId);
    if (policy === "block") {
      settings.blockedProviders = [...settings.blockedProviders, providerId];
    } else if (policy === "confirm") {
      settings.confirmProviders = [...settings.confirmProviders, providerId];
    }
    save();
  }

  // Local Library & Folders actions
  async function persistLibrarySettings() {
    libraryStatus = null;
    settings.libraryEnabled = librarySettings.enabled;
    settings.libraryRetentionDays = librarySettings.maxDays;
    settings.libraryMaxMb = librarySettings.maxMb;
    settings.libraryPath = librarySettings.customDir ?? "";
    try {
      await backend.setLibrarySettings(librarySettings);
      save();
      libraryStatus = t("settings.saved");
    } catch (err) {
      libraryStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function applyRetentionNow() {
    libraryStatus = null;
    try {
      retentionReport = await backend.applyRetentionPolicy(
        librarySettings.maxDays,
        librarySettings.maxMb
      );
    } catch (err) {
      libraryStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function backupLibraryNow() {
    const dest = backupDestPath.trim();
    if (!dest) return;
    libraryStatus = null;
    try {
      const count = await backend.backupLibrary(dest);
      libraryStatus = msg(`Backup saved (${count} items).`, `Backup salvo (${count} itens).`);
    } catch (err) {
      libraryStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function restoreLibraryNow() {
    const src = restoreSrcPath.trim();
    if (!src) return;
    libraryStatus = null;
    try {
      restoreReport = await backend.restoreLibrary(src);
    } catch (err) {
      libraryStatus = `${t("common.error")}: ${err}`;
    }
  }

  function addNamedFolder() {
    const name = newFolderName.trim();
    const path = newFolderPath.trim();
    if (!name || !path) return;
    const folder: NamedFolder = {
      id: `folder-${Date.now().toString(36)}`,
      name,
      path,
    };
    settings.namedFolders = [...settings.namedFolders, folder];
    newFolderName = "";
    newFolderPath = "";
    save();
  }

  function removeNamedFolder(id: string) {
    settings.namedFolders = settings.namedFolders.filter((f) => f.id !== id);
    save();
  }

  async function checkLibrarySyncConflicts() {
    const dir = (librarySettings.customDir ?? settings.libraryPath).trim();
    if (!dir) return;
    syncChecking = true;
    libraryStatus = null;
    try {
      syncConflicts = await backend.checkSyncConflicts(dir);
    } catch (err) {
      libraryStatus = `${t("common.error")}: ${err}`;
    } finally {
      syncChecking = false;
    }
  }

  async function startBatchOcr() {
    const dir = batchOcrDir.trim();
    if (!dir || batchOcrBusy) return;
    batchOcrBusy = true;
    batchOcrError = null;
    batchOcrResult = null;
    try {
      batchOcrResult = await backend.batchOcrFolder(
        dir,
        batchOcrLang.trim() || settings.ocrLanguageTag || "eng"
      );
    } catch (err) {
      batchOcrError = String(err);
    } finally {
      batchOcrBusy = false;
    }
  }

  async function cancelBatchOcr() {
    try {
      await backend.cancelBatchOcr();
    } catch (err) {
      batchOcrError = String(err);
    }
  }

  // Workflows & Profiles actions
  function addQuickAction() {
    const label = newQaLabel.trim();
    const action = newQaAction.trim();
    if (!label || !action) return;
    const item: QuickActionBinding = {
      id: `qa-${Date.now().toString(36)}`,
      label,
      shortcut: newQaShortcut.trim(),
      action,
      enabled: true,
    };
    settings.quickActions = [...settings.quickActions, item];
    newQaLabel = "";
    newQaShortcut = "";
    save();
  }

  function removeQuickAction(id: string) {
    settings.quickActions = settings.quickActions.filter((qa) => qa.id !== id);
    save();
  }

  function addRecipe() {
    recipeError = null;
    const steps = newRecipeSteps
      .split(",")
      .map((s) => s.trim())
      .filter((s): s is RecipeStepKind =>
        availableRecipeSteps.includes(s as RecipeStepKind)
      );
    const candidate: CaptureRecipe = {
      id: `recipe-${Date.now().toString(36)}`,
      name: newRecipeName.trim(),
      steps,
      shortcut: newRecipeShortcut.trim(),
      profileId: newRecipeProfile.trim() || "default",
      profile: newRecipeProfile.trim() || "default",
      enabled: true,
    };
    const errors = validateRecipe(candidate);
    if (errors.length > 0) {
      recipeError = errors.join("; ");
      return;
    }
    settings.recipes = [...settings.recipes, candidate];
    newRecipeName = "";
    newRecipeShortcut = "";
    save();
  }

  function removeRecipe(id: string) {
    settings.recipes = settings.recipes.filter((r) => r.id !== id);
    save();
  }

  function syncToolbarLayoutFromSettings() {
    const unique: string[] = [];
    const seen = new Set<string>();
    for (const id of settings.toolbarOrder) {
      if (typeof id === "string" && id && !seen.has(id)) {
        seen.add(id);
        unique.push(id);
      }
    }
    for (const id of DEFAULT_TOOLBAR_ORDER) {
      if (!seen.has(id)) {
        seen.add(id);
        unique.push(id);
      }
    }
    toolbarLayoutOrder = unique;
  }

  function isToolbarItemVisible(item: string): boolean {
    return settings.toolbarOrder.includes(item);
  }

  function toggleToolbarItemVisibility(item: string, visible: boolean) {
    if (visible) {
      const visibleSet = new Set(settings.toolbarOrder);
      visibleSet.add(item);
      settings.toolbarOrder = toolbarLayoutOrder.filter((id) => visibleSet.has(id));
    } else {
      if (settings.toolbarOrder.length <= 1 && settings.toolbarOrder.includes(item)) return;
      settings.toolbarOrder = settings.toolbarOrder.filter((id) => id !== item);
    }
    save();
  }

  function moveToolbarItem(index: number, delta: -1 | 1) {
    const target = index + delta;
    if (target < 0 || target >= toolbarLayoutOrder.length) return;
    const copy = [...toolbarLayoutOrder];
    const [item] = copy.splice(index, 1);
    if (!item) return;
    copy.splice(target, 0, item);
    toolbarLayoutOrder = copy;
    const visibleSet = new Set(settings.toolbarOrder);
    settings.toolbarOrder = toolbarLayoutOrder.filter((id) => visibleSet.has(id));
    save();
  }

  function resetToolbarOrder() {
    toolbarLayoutOrder = [...DEFAULT_TOOLBAR_ORDER];
    settings.toolbarOrder = [...DEFAULT_TOOLBAR_ORDER];
    save();
  }

  function switchProfile(profileName: string) {
    settings.activeProfile = profileName;
    const found = settings.profiles.find(
      (p) => p.name.toLowerCase() === profileName.toLowerCase()
    );
    if (found) {
      if (found.searchProviderId) settings.searchProviderId = found.searchProviderId;
      if (found.textSearchEngineId) settings.textSearchEngineId = found.textSearchEngineId;
      if (found.ocrLanguageTag !== undefined && found.ocrLanguageTag !== null) {
        settings.ocrLanguageTag = found.ocrLanguageTag;
      }
      if (found.translationTargetLanguage) {
        settings.translationTargetLanguage = found.translationTargetLanguage;
        settings.targetLang = found.translationTargetLanguage;
      }
      if (found.quickActions?.length) settings.quickActions = cloneQuickActions(found.quickActions);
      if (found.recipes?.length) settings.recipes = cloneRecipes(found.recipes);
    }
    save();
  }

  function saveCurrentAsProfile() {
    const name = (newProfileName.trim() || settings.activeProfile || "default").trim();
    const snapshot: SettingsProfile = {
      name,
      searchProviderId: settings.searchProviderId,
      textSearchEngineId: settings.textSearchEngineId,
      ocrLanguageTag: settings.ocrLanguageTag,
      translationTargetLanguage: settings.translationTargetLanguage,
      quickActions: cloneQuickActions(settings.quickActions),
      recipes: cloneRecipes(settings.recipes),
    };
    const rest = settings.profiles.filter((p) => p.name.toLowerCase() !== name.toLowerCase());
    settings.profiles = [...rest, snapshot];
    settings.activeProfile = name;
    newProfileName = "";
    profileStatus = msg(`Profile "${name}" saved.`, `Perfil "${name}" salvo.`);
    save();
  }

  async function exportCurrentProfile() {
    profileStatus = null;
    try {
      await backend.setSettings({ ...settings });
      exportedProfileJson = await backend.exportProfileJson(settings.activeProfile || "default");
      profileStatus = msg("Profile JSON exported.", "JSON do perfil exportado.");
    } catch (err) {
      profileStatus = `${t("common.error")}: ${err}`;
    }
  }

  async function importProfileFromText() {
    const json = importProfileText.trim();
    if (!json) return;
    profileStatus = null;
    try {
      const imported = await backend.importProfileJson(json);
      const refreshed = await backend.getSettings();
      normalizeLoadedSettings(refreshed);
      const importedName = typeof imported.name === "string" ? imported.name : "";
      if (importedName) settings.activeProfile = importedName;
      importProfileText = "";
      profileStatus = msg(`Imported profile "${importedName}".`, `Perfil "${importedName}" importado.`);
    } catch (err) {
      profileStatus = `${t("common.error")}: ${err}`;
    }
  }

  // Hotkey recorder
  const MODIFIER_KEYS = new Set(["Control", "Shift", "Alt", "Meta", "OS", "Super"]);

  function formatKeyName(e: KeyboardEvent): string | null {
    if (e.code === "PrintScreen" || e.key === "PrintScreen") return "PrintScreen";
    if (MODIFIER_KEYS.has(e.key)) return null;
    if (e.key === " ") return "Space";
    if (e.key.length === 1) return e.key.toUpperCase();
    if (/^F\d{1,2}$/i.test(e.key)) return e.key.toUpperCase();
    return e.key;
  }

  function buildGesture(e: KeyboardEvent): string | null {
    const key = formatKeyName(e);
    if (!key) return null;
    const parts: string[] = [];
    if (e.ctrlKey) parts.push("Ctrl");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (e.metaKey) parts.push("Super");
    parts.push(key);
    return parts.join("+");
  }

  function handleRecorderKeydown(e: KeyboardEvent) {
    if (!recordingHotkey) return;
    e.preventDefault();
    e.stopPropagation();

    if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
      stopHotkeyRecording();
      return;
    }

    const gesture = buildGesture(e);
    if (!gesture) return;
    settings.hotkeyGesture = gesture;
    stopHotkeyRecording();
    save();
    void runShortcutCheck(gesture);
  }

  function handleRecorderKeyup(e: KeyboardEvent) {
    if (!recordingHotkey) return;
    if (e.code !== "PrintScreen" && e.key !== "PrintScreen") return;
    e.preventDefault();
    e.stopPropagation();
    const gesture = buildGesture(e);
    if (!gesture) return;
    settings.hotkeyGesture = gesture;
    stopHotkeyRecording();
    save();
    void runShortcutCheck(gesture);
  }

  function startHotkeyRecording() {
    if (recordingHotkey) return;
    recordingHotkey = true;
    hotkeyError = null;
    void backend.setHotkeysPaused(true).catch(() => {});
    window.addEventListener("keydown", handleRecorderKeydown, true);
    window.addEventListener("keyup", handleRecorderKeyup, true);
  }

  function stopHotkeyRecording() {
    if (!recordingHotkey) return;
    recordingHotkey = false;
    window.removeEventListener("keydown", handleRecorderKeydown, true);
    window.removeEventListener("keyup", handleRecorderKeyup, true);
    void backend.setHotkeysPaused(settings.hotkeysPaused).catch(() => {});
  }

  onDestroy(() => {
    stopHotkeyRecording();
    clearTimeout(saveTimer);
  });
</script>

<main class="settings" aria-label={t("settings.title")} style="--zf-accent: {accentCss};">
  <header class="settings-header">
    <h1>{t("app.name")} - {t("settings.title")}</h1>
    <label class="lang-picker">
      <span>{t("settings.language")}</span>
      <select bind:value={settings.appLanguageTag} onchange={save}>
        <option value="">{t("settings.languageAuto")}</option>
        <option value="en">English (en)</option>
        <option value="pt-BR">Portugues (pt-BR)</option>
      </select>
    </label>
  </header>

  {#if !loaded}
    <p class="muted">{t("common.loading")}</p>
  {:else}
    <!-- Accessibility & Shortcuts -->
    <section>
      <h2>{msg("Accessibility & Shortcuts", "Acessibilidade e Atalhos")}</h2>
      <div class="row">
        <div class="row-label">
          <span>{msg("Overlay shortcut", "Atalho do overlay")}</span>
          {#if recordingHotkey}
            <small id="hotkey-hint" class="muted">
              {msg(
                "Press shortcut (supports PrintScreen) or Esc to cancel.",
                "Pressione o atalho (suporta PrintScreen) ou Esc para cancelar."
              )}
            </small>
          {/if}
        </div>
        <div class="hotkey-controls">
          <input
            type="text"
            bind:value={settings.hotkeyGesture}
            placeholder="Ctrl+Alt+Z"
            aria-label={msg("Overlay shortcut", "Atalho do overlay")}
            aria-describedby={recordingHotkey ? "hotkey-hint" : undefined}
            readonly={recordingHotkey}
            onchange={() => void runShortcutCheck(settings.hotkeyGesture)}
          />
          <button
            type="button"
            class="secondary record-btn"
            class:recording={recordingHotkey}
            onclick={() => (recordingHotkey ? stopHotkeyRecording() : startHotkeyRecording())}
          >
            {recordingHotkey ? t("common.cancel") : msg("Record", "Gravar")}
          </button>
          <button
            type="button"
            class="secondary"
            onclick={() => void runShortcutCheck(settings.hotkeyGesture)}
            disabled={shortcutChecking}
          >
            {shortcutChecking ? t("common.loading") : msg("Check", "Verificar")}
          </button>
        </div>
      </div>

      {#if shortcutDiag}
        <div
          class="status-card"
          class:status-ok={!shortcutDiag.hasConflict && shortcutDiag.valid}
          class:status-warn={shortcutDiag.hasConflict && shortcutDiag.severity === "warning"}
          class:status-err={!shortcutDiag.valid || shortcutDiag.severity === "error"}
          role="status"
        >
          <div class="status-title">
            {#if shortcutDiag.hasConflict}
              {t("settings.shortcutConflict")} ({shortcutDiag.severity})
            {:else}
              {msg("Shortcut OK", "Atalho valido")}
            {/if}
            {#if shortcutDiag.normalized}
              <code>{shortcutDiag.normalized}</code>
            {/if}
          </div>
          <p class="muted">{shortcutDiag.message}</p>
        </div>
      {/if}

      <label class="row">
        <span>{msg("Pause global hotkeys", "Pausar atalhos globais")}</span>
        <input
          type="checkbox"
          checked={settings.hotkeysPaused}
          onchange={(e) => void toggleHotkeysPaused(e.currentTarget.checked)}
        />
      </label>
      {#if hotkeyError}
        <p class="error-note">{hotkeyError}</p>
      {/if}
      <label class="row">
        <span>{msg("Ignore hotkey while a fullscreen app has focus", "Ignorar atalho com app em tela cheia")}</span>
        <input type="checkbox" bind:checked={settings.ignoreHotkeyInFullscreen} onchange={save} />
      </label>

      <label class="row">
        <span>{t("settings.highContrast")}</span>
        <input type="checkbox" bind:checked={settings.highContrast} onchange={save} />
      </label>
      <label class="row">
        <span>{t("settings.reducedMotion")}</span>
        <input type="checkbox" bind:checked={settings.reducedMotion} onchange={save} />
      </label>
      <label class="row">
        <span>{t("settings.uiScale")} ({Math.round(settings.uiScale * 100)}%)</span>
        <input
          type="range"
          min="0.75"
          max="1.75"
          step="0.05"
          bind:value={settings.uiScale}
          onchange={save}
          aria-label={t("settings.uiScale")}
        />
      </label>
    </section>

    <!-- Capture & Diagnostics -->
    <section>
      <h2>{msg("Capture & Diagnostics", "Captura e Diagnostico")}</h2>
      <div class="card-box">
        <div class="card-head">
          <strong>{t("capture.diagnostics")}</strong>
          <button
            type="button"
            class="secondary"
            onclick={() => void reconnectDiagnostics()}
            disabled={diagLoading}
          >
            {diagLoading ? t("common.loading") : t("capture.reconnect")}
          </button>
        </div>
        {#if captureDiag}
          <p class="detail-line">
            {t("capture.portalBackend", {
              backend: captureDiag.backend,
              session: captureDiag.session_type,
            })}
          </p>
          <p class="muted">
            Portal: {captureDiag.portal_available ? t("common.enabled") : t("common.disabled")}
          </p>
          {#if captureDiag.last_error}
            <p class="error-note">{captureDiag.last_error}</p>
          {/if}
        {:else if diagError}
          <p class="error-note">{diagError}</p>
        {:else}
          <p class="muted">{t("common.loading")}</p>
        {/if}
      </div>

      <div class="row">
        <div class="row-label">
          <span>{t("edit.filenameTemplate")}</span>
          <small class="muted">{filenamePreview}</small>
        </div>
        <input
          type="text"
          bind:value={settings.filenameTemplate}
          oninput={() => void refreshFilenamePreview()}
          onchange={save}
          aria-label={t("edit.filenameTemplate")}
        />
      </div>

      <label class="row">
        <span>{t("settings.autostart")}</span>
        <input
          type="checkbox"
          checked={settings.autostartEnabled}
          disabled={autostartBusy}
          onchange={(e) => void toggleAutostart(e.currentTarget.checked)}
        />
      </label>
      {#if autostartError}
        <p class="error-note">{autostartError}</p>
      {/if}
    </section>

    <!-- Overlay -->
    <section>
      <h2>{msg("Overlay", "Sobreposicao")}</h2>
      <label class="row">
        <span>{msg("UI sounds", "Sons da interface")}</span>
        <input type="checkbox" bind:checked={settings.uiSounds} onchange={save} />
      </label>
      <label class="row">
        <span>{msg("Scan QR codes automatically", "Ler codigos QR automaticamente")}</span>
        <input type="checkbox" bind:checked={settings.scanQrCodes} onchange={save} />
      </label>
      <label class="row">
        <span>{msg("Zoom while drawing the lasso", "Zoom ao desenhar o laco")}</span>
        <input type="checkbox" bind:checked={settings.overlayZoom} onchange={save} />
      </label>
      <label class="row">
        <span>{msg("Enable overlay pen (Ctrl+drag to draw, Ctrl+Z to undo)", "Caneta no overlay (Ctrl+arrastar para desenhar)")}</span>
        <input type="checkbox" bind:checked={settings.overlayPenEnabled} onchange={save} />
      </label>
      <label class="row">
        <span>{msg("Use system accent color", "Usar cor de destaque do sistema")}</span>
        <input type="checkbox" bind:checked={settings.useSystemAccent} onchange={save} />
      </label>
      <label class="row">
        <span>{msg("Lasso minimum diagonal (px)", "Diagonal minima do laco (px)")}</span>
        <input type="number" bind:value={settings.lassoMinDiagonalPx} min="1" onchange={save} />
      </label>
    </section>

    <!-- OCR & Translation -->
    <section>
      <h2>{msg("OCR & Translation", "OCR e Traducao")}</h2>
      <label class="row">
        <span>{msg("Use Google Lens OCR", "Usar OCR do Google Lens")}</span>
        <input type="checkbox" bind:checked={settings.useGoogleLensOcr} onchange={save} />
      </label>
      <label class="row">
        <span>{t("ocr.languages")} (Tesseract: eng, por)</span>
        <input type="text" bind:value={settings.ocrLanguageTag} placeholder="eng" onchange={save} />
      </label>

      <div class="card-box">
        <div class="card-head">
          <strong>{t("ocr.manageLanguages")}</strong>
          <button
            type="button"
            class="secondary"
            onclick={() => void loadOcrCatalog()}
            disabled={ocrCatalogLoading}
          >
            {ocrCatalogLoading ? t("common.loading") : t("common.retry")}
          </button>
        </div>
        {#if ocrCatalog}
          <div class="chip-grid">
            {#each ocrCatalog.installed as langTag}
              {@const active = settings.ocrLanguageTag.split("+").includes(langTag)}
              <button
                type="button"
                class="chip-btn"
                class:chip-active={active}
                onclick={() => toggleOcrLangChip(langTag)}
              >
                {langTag}
              </button>
            {/each}
          </div>
          {#if ocrCatalog.installed.length === 0}
            <p class="muted">
              {t("ocr.missingPackageHint", { pkg: "tesseract-ocr-eng", language: "English" })}
            </p>
          {/if}
          {#if ocrCatalog.install_guidance}
            <p class="muted">{ocrCatalog.install_guidance}</p>
          {/if}
        {:else if ocrCatalogError}
          <p class="error-note">{ocrCatalogError}</p>
        {/if}
      </div>

      <label class="row">
        <span>{t("translate.targetLang")}</span>
        <select
          bind:value={settings.translationTargetLanguage}
          onchange={onTranslationLanguageChange}
        >
          {#each translationLanguages as lang}
            <option value={lang.code}>{lang.name}</option>
          {/each}
        </select>
      </label>

      <!-- Offline Translation Status -->
      <div class="card-box">
        <div class="card-head">
          <strong>
            {offlineStatus?.available
              ? t("translate.offlineAvailable")
              : t("translate.offlineUnavailable")}
          </strong>
          <button
            type="button"
            class="secondary"
            onclick={() => void checkOfflineStatus()}
            disabled={offlineChecking}
          >
            {offlineChecking ? t("common.loading") : t("common.retry")}
          </button>
        </div>
        {#if offlineStatus}
          <p class="detail-line">
            Provider: {offlineStatus.provider ?? t("common.none")} | LibreTranslate:
            {offlineStatus.libretranslate_local_reachable ? t("common.yes") : t("common.no")} ({offlineStatus.libretranslate_url})
          </p>
          <p class="muted">
            Argos: {offlineStatus.argos_translate_available ? t("common.yes") : t("common.no")} | trans CLI:
            {offlineStatus.trans_cli_available ? t("common.yes") : t("common.no")} - {offlineStatus.details}
          </p>
        {:else if offlineError}
          <p class="error-note">{offlineError}</p>
        {/if}
      </div>

      <!-- Personal Glossary -->
      <div class="card-box">
        <div class="card-head">
          <strong>{t("translate.glossary")}</strong>
          <button type="button" class="secondary" onclick={() => void persistGlossary()}>
            {t("common.save")}
          </button>
        </div>
        <div class="inline-form">
          <input
            type="text"
            bind:value={newGlossarySource}
            placeholder={msg("Source term", "Termo origem")}
            aria-label={msg("Source term", "Termo origem")}
          />
          <input
            type="text"
            bind:value={newGlossaryTarget}
            placeholder={msg("Target term", "Termo destino")}
            aria-label={msg("Target term", "Termo destino")}
          />
          <input
            type="text"
            class="compact-input"
            bind:value={newGlossaryPair}
            placeholder="en->pt"
            aria-label={msg("Language pair", "Par de idiomas")}
          />
          <button type="button" class="secondary" onclick={() => void addGlossaryEntry()}>
            +
          </button>
        </div>
        {#if glossary.length > 0}
          <ul class="item-list">
            {#each glossary as entry, idx}
              <li>
                <span><code>{entry.lang_pair}</code> {entry.source} -> {entry.target}</span>
                <button
                  type="button"
                  class="secondary small-btn"
                  onclick={() => void removeGlossaryEntry(idx)}
                >
                  {t("common.delete")}
                </button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="muted">{msg("No glossary entries yet.", "Nenhuma regra no glossario ainda.")}</p>
        {/if}
        {#if glossaryStatus}<p class="muted">{glossaryStatus}</p>{/if}
      </div>

      <!-- Translation Memory Viewer -->
      <div class="card-box">
        <strong>{t("translate.memory")}</strong>
        <div class="inline-form">
          <input
            type="text"
            bind:value={tmSource}
            placeholder={msg("Source text", "Texto original")}
            aria-label={msg("Source text", "Texto original")}
          />
          <input
            type="text"
            bind:value={tmTarget}
            placeholder={msg("Translated text", "Texto traduzido")}
            aria-label={msg("Translated text", "Texto traduzido")}
          />
          <input
            type="text"
            class="tiny-input"
            bind:value={tmSourceLang}
            placeholder="en"
            aria-label={t("translate.sourceLang")}
          />
          <input
            type="text"
            class="tiny-input"
            bind:value={tmTargetLang}
            placeholder="pt"
            aria-label={t("translate.targetLang")}
          />
        </div>
        <div class="btn-group">
          <button type="button" class="secondary" onclick={() => void lookupTranslationMemory()}>
            {t("common.search")}
          </button>
          <button type="button" class="secondary" onclick={() => void saveTranslationMemory()}>
            {t("common.save")}
          </button>
        </div>
        {#if tmResult}
          <p class="detail-line">
            [{tmResult.source_lang}->{tmResult.target_lang}] {tmResult.source_text} => {tmResult.target_text}
          </p>
        {/if}
        {#if tmStatus}<p class="muted">{tmStatus}</p>{/if}
      </div>

      <!-- Per-App Target Language Rules -->
      <div class="card-box">
        <div class="card-head">
          <strong>{t("translate.perAppLanguage")}</strong>
          <button type="button" class="secondary" onclick={() => void detectActiveAppForRule()}>
            {msg("Detect active app", "Detectar app ativo")}
          </button>
        </div>
        <div class="inline-form">
          <input
            type="text"
            bind:value={newRuleApp}
            placeholder={msg("App class/name (e.g. firefox)", "Nome/classe do app")}
            aria-label={t("translate.perAppLanguage")}
          />
          <select bind:value={newRuleLang}>
            {#each translationLanguages as lang}
              <option value={lang.code}>{lang.name}</option>
            {/each}
          </select>
          <button type="button" class="secondary" onclick={() => void addAppRule()}>+</button>
        </div>
        {#if appRules.length > 0}
          <ul class="item-list">
            {#each appRules as rule, idx}
              <li>
                <span>{rule.app_name} -> <code>{rule.target_lang}</code></span>
                <button
                  type="button"
                  class="secondary small-btn"
                  onclick={() => void removeAppRule(idx)}
                >
                  {t("common.delete")}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        {#if appRuleStatus}<p class="muted">{appRuleStatus}</p>{/if}
      </div>
    </section>

    <!-- Search & Privacy -->
    <section>
      <h2>{msg("Search & Privacy", "Busca e Privacidade")}</h2>
      <label class="row">
        <span>{msg("Text search engine", "Buscador de texto")}</span>
        <select bind:value={settings.textSearchEngineId} onchange={save}>
          {#each allTextEngines as engine}
            <option value={engine.id}>{engine.name}</option>
          {/each}
        </select>
      </label>
      <label class="row">
        <span>{msg("Image search provider", "Provedor de busca visual")}</span>
        <select bind:value={settings.searchProviderId} onchange={save}>
          {#each visualProviders as provider}
            <option value={provider.id}>{provider.name}</option>
          {/each}
        </select>
      </label>
      <label class="row">
        <span>{t("search.selfHostedUrl")}</span>
        <input
          type="text"
          bind:value={settings.selfHostedVisualUrl}
          placeholder="https://search.example.local/visual"
          onchange={save}
        />
      </label>

      <!-- Custom Text Search Engines -->
      <div class="card-box">
        <strong>{t("search.customEngine")}</strong>
        <div class="inline-form">
          <input
            type="text"
            bind:value={newEngineName}
            placeholder={msg("Engine name", "Nome do buscador")}
          />
          <input
            type="text"
            bind:value={newEngineTemplate}
            placeholder={"https://searx.local/search?q={query}"}
          />
          <button type="button" class="secondary" onclick={addCustomSearchEngine}>+</button>
        </div>
        <div class="inline-form">
          <input
            type="text"
            bind:value={searchPreviewQuery}
            placeholder={t("search.query")}
            aria-label={t("search.query")}
          />
          <small class="muted truncate">{previewSearchUrlValue}</small>
        </div>
        {#if settings.customSearchEngines.length > 0}
          <ul class="item-list">
            {#each settings.customSearchEngines as engine (engine.id)}
              <li>
                <span class="truncate"><strong>{engine.name}</strong>: {engine.urlTemplate}</span>
                <button
                  type="button"
                  class="secondary small-btn"
                  onclick={() => removeCustomSearchEngine(engine.id)}
                >
                  {t("common.delete")}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>

      <!-- Per-Provider Block / Confirm Policy -->
      <div class="card-box">
        <strong>{msg("Provider privacy policy", "Politica de privacidade por provedor")}</strong>
        <ul class="item-list">
          {#each visualProviders as provider (provider.id)}
            <li>
              <span>{provider.name}</span>
              <select
                value={getProviderPolicy(provider.id)}
                aria-label={`${provider.name} policy`}
                onchange={(e) =>
                  setProviderPolicy(
                    provider.id,
                    e.currentTarget.value as "allow" | "confirm" | "block"
                  )}
              >
                <option value="allow">{msg("Allow", "Permitir")}</option>
                <option value="confirm">{t("common.confirm")}</option>
                <option value="block">{msg("Block", "Bloquear")}</option>
              </select>
            </li>
          {/each}
        </ul>
      </div>

      <!-- Sharing Disclosure Preview -->
      <div class="card-box">
        <div class="card-head">
          <strong>{msg("Sharing disclosure preview", "Previa de compartilhamento de dados")}</strong>
          <select
            bind:value={disclosureActionId}
            onchange={() => void loadDisclosure(disclosureActionId)}
          >
            {#each disclosureActions as act}
              <option value={act}>{act}</option>
            {/each}
          </select>
        </div>
        {#if disclosure}
          <p class="detail-line">
            {t("search.shareDisclosure", { provider: disclosure.destinationHost })}
          </p>
          <p class="muted">{t("search.dataSent", { items: disclosure.dataType })}</p>
          <p class="muted">
            {t("search.intermediaries", {
              items:
                disclosure.intermediaries.length > 0
                  ? disclosure.intermediaries.join(", ")
                  : t("common.none"),
            })}
          </p>
          <p class="muted">{disclosure.summary}</p>
        {:else if disclosureError}
          <p class="error-note">{disclosureError}</p>
        {/if}
      </div>
    </section>

    <!-- Local Library & Folders -->
    <section>
      <h2>{t("library.title")} & {t("library.namedFolders")}</h2>
      <label class="row">
        <span>{msg("Enable local capture library", "Ativar biblioteca local de capturas")}</span>
        <input
          type="checkbox"
          bind:checked={librarySettings.enabled}
          onchange={() => void persistLibrarySettings()}
        />
      </label>
      <div class="row">
        <span>{t("library.retention")} ({msg("days", "dias")})</span>
        <input
          type="number"
          min="1"
          bind:value={librarySettings.maxDays}
          onchange={() => void persistLibrarySettings()}
        />
      </div>
      <div class="row">
        <span>{msg("Max library size (MB)", "Tamanho maximo (MB)")}</span>
        <input
          type="number"
          min="10"
          bind:value={librarySettings.maxMb}
          onchange={() => void persistLibrarySettings()}
        />
      </div>
      <div class="row">
        <span>{t("library.trash")} ({msg("days", "dias")})</span>
        <input
          type="number"
          min="1"
          bind:value={librarySettings.trashRetentionDays}
          onchange={() => void persistLibrarySettings()}
        />
      </div>

      <div class="btn-group">
        <button type="button" class="secondary" onclick={() => void applyRetentionNow()}>
          {msg("Apply retention now", "Aplicar retencao agora")}
        </button>
      </div>
      {#if retentionReport}
        <p class="muted">
          {tp(
            "library.itemCountOne",
            "library.itemCountMany",
            retentionReport.remainingCount,
            undefined,
            "library.itemCountZero"
          )} - removed age: {retentionReport.removedByAge}, size: {retentionReport.removedBySize}
        </p>
      {/if}

      <!-- Syncable Library Path + Conflict Check -->
      <div class="card-box">
        <strong>{msg("Syncable library folder", "Pasta sincronizavel da biblioteca")}</strong>
        <div class="inline-form">
          <input
            type="text"
            value={librarySettings.customDir ?? settings.libraryPath}
            placeholder="~/Nextcloud/ZeroFlowLibrary"
            onchange={(e) => {
              const val = e.currentTarget.value.trim();
              librarySettings.customDir = val || null;
              void persistLibrarySettings();
            }}
          />
          <button
            type="button"
            class="secondary"
            onclick={() => void checkLibrarySyncConflicts()}
            disabled={syncChecking}
          >
            {syncChecking ? t("common.loading") : t("library.syncConflicts")}
          </button>
        </div>
        {#if syncConflicts}
          <p class="detail-line">
            {syncConflicts.hasConflicts
              ? msg(
                  `Conflicts: ${syncConflicts.conflictFiles.length}, Missing: ${syncConflicts.missingImages.length}, Duplicates: ${syncConflicts.duplicateIds.length}`,
                  `Conflitos: ${syncConflicts.conflictFiles.length}, Ausentes: ${syncConflicts.missingImages.length}, Duplicados: ${syncConflicts.duplicateIds.length}`
                )
              : msg("No sync conflicts detected.", "Nenhum conflito de sincronizacao detectado.")}
          </p>
        {/if}
      </div>

      <!-- Backup & Restore -->
      <div class="card-box">
        <strong>{t("library.backup")} / {t("library.restore")}</strong>
        <div class="inline-form">
          <input type="text" bind:value={backupDestPath} placeholder="backup.json" />
          <button type="button" class="secondary" onclick={() => void backupLibraryNow()}>
            {t("library.backup")}
          </button>
        </div>
        <div class="inline-form">
          <input type="text" bind:value={restoreSrcPath} placeholder="backup.json" />
          <button type="button" class="secondary" onclick={() => void restoreLibraryNow()}>
            {t("library.restore")}
          </button>
        </div>
        {#if restoreReport}
          <p class="muted">
            Restored: {restoreReport.restoredCount}, Skipped: {restoreReport.skippedCount}
          </p>
        {/if}
        {#if libraryStatus}<p class="muted">{libraryStatus}</p>{/if}
      </div>

      <!-- Named Destination Folders -->
      <div class="card-box">
        <strong>{t("library.namedFolders")}</strong>
        <div class="inline-form">
          <input
            type="text"
            bind:value={newFolderName}
            placeholder={msg("Folder label", "Nome da pasta")}
          />
          <input
            type="text"
            bind:value={newFolderPath}
            placeholder="/home/user/Pictures/Receipts"
          />
          <button type="button" class="secondary" onclick={addNamedFolder}>+</button>
        </div>
        {#if settings.namedFolders.length > 0}
          <ul class="item-list">
            {#each settings.namedFolders as folder (folder.id)}
              <li>
                <span class="truncate"><strong>{folder.name}</strong>: {folder.path}</span>
                <button
                  type="button"
                  class="secondary small-btn"
                  onclick={() => removeNamedFolder(folder.id)}
                >
                  {t("common.delete")}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>

      <!-- Batch OCR Folder -->
      <div class="card-box">
        <strong>{msg("Batch OCR folder", "OCR em lote de pasta")}</strong>
        <div class="inline-form">
          <input
            type="text"
            bind:value={batchOcrDir}
            placeholder="/home/user/Pictures/Screenshots"
          />
          <input
            type="text"
            class="tiny-input"
            bind:value={batchOcrLang}
            placeholder="eng"
            aria-label={t("ocr.languages")}
          />
          <button
            type="button"
            class="secondary"
            onclick={() => void startBatchOcr()}
            disabled={batchOcrBusy || !batchOcrDir.trim()}
          >
            {batchOcrBusy ? t("common.loading") : t("ocr.recognize")}
          </button>
          {#if batchOcrBusy}
            <button type="button" class="secondary" onclick={() => void cancelBatchOcr()}>
              {t("common.cancel")}
            </button>
          {/if}
        </div>
        {#if batchOcrResult}
          <p class="detail-line">
            {t("ocr.batchProgress", {
              done: batchOcrResult.succeeded,
              total: batchOcrResult.total,
            })} (failed: {batchOcrResult.failed}, cancelled: {batchOcrResult.cancelled ? t("common.yes") : t("common.no")})
          </p>
        {/if}
        {#if batchOcrError}<p class="error-note">{batchOcrError}</p>{/if}
      </div>
    </section>

    <!-- Workflows & Profiles -->
    <section>
      <h2>{msg("Workflows & Profiles", "Fluxos e Perfis")}</h2>

      <!-- Profiles Switcher & Export/Import -->
      <div class="card-box">
        <div class="card-head">
          <strong>{t("settings.profiles")}</strong>
          <select
            value={settings.activeProfile}
            onchange={(e) => switchProfile(e.currentTarget.value)}
            aria-label={t("recipes.profile")}
          >
            {#each profileNames as pName}
              <option value={pName}>{pName}</option>
            {/each}
          </select>
        </div>
        <div class="inline-form">
          <input
            type="text"
            bind:value={newProfileName}
            placeholder={msg("New profile name", "Nome do novo perfil")}
          />
          <button type="button" class="secondary" onclick={saveCurrentAsProfile}>
            {t("common.save")}
          </button>
          <button type="button" class="secondary" onclick={() => void exportCurrentProfile()}>
            {t("settings.exportProfile")}
          </button>
        </div>
        {#if exportedProfileJson}
          <textarea rows="4" readonly value={exportedProfileJson} aria-label={t("settings.exportProfile")}></textarea>
        {/if}
        <div class="inline-form">
          <textarea
            rows="3"
            bind:value={importProfileText}
            placeholder={msg("Paste exported profile JSON here...", "Cole o JSON do perfil aqui...")}
            aria-label={t("settings.importProfile")}
          ></textarea>
          <button
            type="button"
            class="secondary"
            onclick={() => void importProfileFromText()}
            disabled={!importProfileText.trim()}
          >
            {t("settings.importProfile")}
          </button>
        </div>
        {#if profileStatus}<p class="muted">{profileStatus}</p>{/if}
      </div>

      <!-- Toolbar Order -->
      <div class="card-box">
        <div class="card-head">
          <strong>{t("settings.toolbarOrder")}</strong>
          <button type="button" class="secondary" onclick={resetToolbarOrder}>
            {t("common.reset")}
          </button>
        </div>
        <ul class="item-list">
          {#each toolbarLayoutOrder as item, idx (item)}
            {@const visible = isToolbarItemVisible(item)}
            <li>
              <label class="inline-check">
                <input
                  type="checkbox"
                  checked={visible}
                  disabled={visible && settings.toolbarOrder.length <= 1}
                  aria-label={msg(`Show ${item}`, `Mostrar ${item}`)}
                  onchange={(e) => toggleToolbarItemVisibility(item, e.currentTarget.checked)}
                />
                <span class:muted={!visible}>{idx + 1}. {item}</span>
              </label>
              <div class="btn-group">
                <button
                  type="button"
                  class="secondary small-btn"
                  disabled={idx === 0}
                  onclick={() => moveToolbarItem(idx, -1)}
                  aria-label={`Move ${item} up`}
                >
                  Up
                </button>
                <button
                  type="button"
                  class="secondary small-btn"
                  disabled={idx === toolbarLayoutOrder.length - 1}
                  onclick={() => moveToolbarItem(idx, 1)}
                  aria-label={`Move ${item} down`}
                >
                  Down
                </button>
              </div>
            </li>
          {/each}
        </ul>
      </div>

      <!-- Quick Actions -->
      <div class="card-box">
        <strong>{t("recipes.quickActions")}</strong>
        <div class="inline-form">
          <input type="text" bind:value={newQaLabel} placeholder={msg("Label", "Rotulo")} />
          <input type="text" class="compact-input" bind:value={newQaShortcut} placeholder="Ctrl+K" />
          <input type="text" class="compact-input" bind:value={newQaAction} placeholder="copy_image" />
          <button type="button" class="secondary" onclick={addQuickAction}>+</button>
        </div>
        <ul class="item-list">
          {#each settings.quickActions as qa (qa.id)}
            <li>
              <label class="inline-check">
                <input type="checkbox" bind:checked={qa.enabled} onchange={save} />
                <span>{qa.label}</span>
              </label>
              <div class="btn-group">
                <input
                  type="text"
                  class="compact-input"
                  bind:value={qa.shortcut}
                  onchange={save}
                  aria-label={`${qa.label} shortcut`}
                />
                <button
                  type="button"
                  class="secondary small-btn"
                  onclick={() => removeQuickAction(qa.id)}
                >
                  {t("common.delete")}
                </button>
              </div>
            </li>
          {/each}
        </ul>
      </div>

      <!-- Capture Recipes -->
      <div class="card-box">
        <strong>{t("recipes.title")}</strong>
        <div class="inline-form">
          <input type="text" bind:value={newRecipeName} placeholder={msg("Recipe name", "Nome da receita")} />
          <input
            type="text"
            bind:value={newRecipeSteps}
            placeholder="capture_region, ocr, copy_text"
          />
          <input
            type="text"
            class="compact-input"
            bind:value={newRecipeShortcut}
            placeholder="Ctrl+Shift+R"
          />
          <input
            type="text"
            class="tiny-input"
            bind:value={newRecipeProfile}
            placeholder="default"
          />
          <button type="button" class="secondary" onclick={addRecipe}>+</button>
        </div>
        {#if recipeError}<p class="error-note">{recipeError}</p>{/if}
        <ul class="item-list">
          {#each settings.recipes as recipe (recipe.id)}
            <li>
              <div class="recipe-item">
                <label class="inline-check">
                  <input type="checkbox" bind:checked={recipe.enabled} onchange={save} />
                  <strong>{recipe.name}</strong>
                </label>
                <small class="muted">
                  [{recipeProfileId(recipe)}] {recipe.steps.join(" -> ")}
                  {recipe.shortcut ? ` (${recipe.shortcut})` : ""}
                </small>
              </div>
              <button
                type="button"
                class="secondary small-btn"
                onclick={() => removeRecipe(recipe.id)}
              >
                {t("common.delete")}
              </button>
            </li>
          {/each}
        </ul>
      </div>
    </section>

    <!-- Live Preview -->
    <section class="preview-section" aria-live="polite">
      <h2>{msg("Live preview", "Previa ao vivo")}</h2>
      <div class="preview" class:preview-zoom={settings.overlayZoom}>
        <div class="preview-toolbar">
          <span class="preview-label">{msg("Selection actions", "Acoes de selecao")}</span>
          <span class="preview-provider">{settings.searchProviderId}</span>
        </div>
        <div class="preview-canvas">
          <div class="preview-lasso" aria-hidden="true"></div>
          <span class="preview-hint">{msg("Drag to select", "Arraste para selecionar")}</span>
          {#if settings.overlayZoom}<span class="preview-lens">Zoom</span>{/if}
        </div>
        <div class="preview-meta">
          <span>
            {t("common.search")}: {allTextEngines.find((engine) => engine.id === settings.textSearchEngineId)?.name ??
              settings.textSearchEngineId}
          </span>
          <span>{t("translate.title")}: {settings.translationTargetLanguage}</span>
          <span>Min: {settings.lassoMinDiagonalPx}px</span>
          <span>
            {settings.overlayZoom
              ? msg("Zoom enabled", "Zoom ativado")
              : msg("Zoom disabled", "Zoom desativado")}
          </span>
        </div>
      </div>
    </section>

    <!-- General -->
    <section>
      <h2>{msg("General", "Geral")}</h2>
      <div class="row">
        <span>{msg("Show onboarding now", "Mostrar introducao agora")}</span>
        <button
          class="secondary"
          type="button"
          onclick={() => {
            settings.onboardingCompleted = false;
            save();
            showOnboarding = true;
          }}
        >
          {msg("Show onboarding", "Mostrar introducao")}
        </button>
      </div>
      <label class="row">
        <span>{msg("Keep music history", "Manter historico musical")}</span>
        <input type="checkbox" bind:checked={settings.saveMusicHistory} onchange={save} />
      </label>
    </section>

    <footer>
      <button type="button" onclick={save}>{t("common.save")}</button>
      {#if savedToast}<span class="saved" role="status">{t("settings.saved")}</span>{/if}
      {#if saveError}<span class="error-note">{saveError}</span>{/if}
    </footer>
  {/if}
  {#if showOnboarding}
    <Onboarding onDone={finishOnboarding} />
  {/if}
</main>

<style>
  .settings {
    padding: 1.5rem 2rem;
    max-width: 720px;
    font-family: system-ui, sans-serif;
    color: var(--zf-text, #e4e4e7);
    background: var(--zf-bg, #18181b);
    height: 100vh;
    overflow-y: auto;
    box-sizing: border-box;
  }
  .settings-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    flex-wrap: wrap;
    margin-bottom: 1rem;
  }
  .lang-picker {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.85rem;
  }
  .lang-picker select {
    width: auto;
  }
  h1 {
    font-size: 1.25rem;
    margin: 0;
  }
  h2 {
    font-size: 0.85rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--zf-muted, #a1a1aa);
    margin: 0 0 0.6rem;
  }
  section {
    border-top: 1px solid var(--zf-border, #27272a);
    padding: 1rem 0;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.35rem 0;
  }
  .row span {
    font-size: 0.9rem;
    min-width: 0;
  }
  .row-label {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }
  .hotkey-controls {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-shrink: 0;
  }
  .hotkey-controls input[type="text"] {
    width: 9.5rem;
  }
  input[type="text"],
  input[type="number"],
  select,
  textarea {
    background: var(--zf-surface, #27272a);
    border: 1px solid var(--zf-border, #3f3f46);
    color: var(--zf-text, #e4e4e7);
    border-radius: 6px;
    padding: 0.35rem 0.6rem;
    font-size: 0.88rem;
    box-sizing: border-box;
  }
  .row > input[type="text"],
  .row > select {
    width: 14rem;
    max-width: 14rem;
  }
  textarea {
    width: 100%;
    font-family: monospace;
    font-size: 0.8rem;
  }
  select {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  input[type="number"] {
    width: 6rem;
  }
  input[type="checkbox"] {
    transform: scale(1.15);
    accent-color: var(--zf-accent);
    flex-shrink: 0;
  }
  input[type="range"] {
    width: 11rem;
    accent-color: var(--zf-accent);
  }
  .card-box,
  .status-card {
    margin: 0.5rem 0;
    padding: 0.75rem;
    border-radius: 8px;
    border: 1px solid var(--zf-border, #3f3f46);
    background: var(--zf-surface-elevated, #202124);
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .status-card.status-ok {
    border-color: #22c55e;
  }
  .status-card.status-warn {
    border-color: #f59e0b;
  }
  .status-card.status-err {
    border-color: #ef4444;
  }
  .status-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.85rem;
    font-weight: 600;
  }
  .card-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .detail-line {
    margin: 0;
    font-size: 0.84rem;
  }
  .inline-form {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    flex-wrap: wrap;
  }
  .inline-form input[type="text"],
  .inline-form select,
  .inline-form textarea {
    flex: 1;
    min-width: 7rem;
  }
  .compact-input {
    max-width: 8rem;
  }
  .tiny-input {
    max-width: 4.5rem;
  }
  .btn-group {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .chip-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .chip-btn {
    padding: 0.2rem 0.55rem;
    border-radius: 999px;
    font-size: 0.78rem;
    background: var(--zf-surface, #27272a);
    border: 1px solid var(--zf-border, #3f3f46);
    color: var(--zf-text, #e4e4e7);
  }
  .chip-btn.chip-active {
    background: var(--zf-accent);
    border-color: var(--zf-accent);
    color: #fff;
  }
  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .item-list li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    padding: 0.3rem 0.45rem;
    border-radius: 6px;
    background: var(--zf-surface, #27272a);
    font-size: 0.84rem;
  }
  .inline-check {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .recipe-item {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }
  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .preview-section {
    padding-bottom: 0.5rem;
  }
  .preview {
    overflow: hidden;
    border: 1px solid var(--zf-border, #3f3f46);
    border-radius: 8px;
    background: #111113;
  }
  .preview-toolbar,
  .preview-meta {
    display: flex;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.6rem 0.75rem;
    color: var(--zf-muted, #a1a1aa);
    font-size: 0.75rem;
  }
  .preview-label {
    color: var(--zf-text, #e4e4e7);
  }
  .preview-provider {
    color: var(--zf-accent);
  }
  .preview-canvas {
    position: relative;
    height: 8rem;
    margin: 0 0.5rem;
    border: 1px solid var(--zf-border, #27272a);
    background: var(--zf-surface-elevated, #202124);
  }
  .preview-lasso {
    position: absolute;
    left: 24%;
    top: 26%;
    width: 42%;
    height: 43%;
    border: 2px solid var(--zf-accent);
    border-radius: 48% 52% 44% 56%;
    background: color-mix(in srgb, var(--zf-accent) 14%, transparent);
    box-shadow: 0 0 14px color-mix(in srgb, var(--zf-accent) 45%, transparent);
  }
  .preview-hint {
    position: absolute;
    right: 0.7rem;
    bottom: 0.6rem;
    color: var(--zf-muted, #71717a);
    font-size: 0.75rem;
  }
  .preview-lens {
    position: absolute;
    left: 0.7rem;
    top: 0.6rem;
    color: var(--zf-accent);
    font-size: 0.7rem;
  }
  .preview-meta {
    justify-content: flex-start;
    flex-wrap: wrap;
    border-top: 1px solid var(--zf-border, #27272a);
  }
  footer {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding-top: 1.2rem;
    border-top: 1px solid var(--zf-border, #27272a);
  }
  button {
    background: var(--zf-accent);
    color: white;
    border: none;
    border-radius: 8px;
    padding: 0.5rem 1.4rem;
    font-size: 0.9rem;
    cursor: pointer;
  }
  button:hover:not(:disabled) {
    filter: brightness(0.92);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button.secondary {
    background: var(--zf-surface, #27272a);
    border: 1px solid var(--zf-border, #3f3f46);
    color: var(--zf-text, #e4e4e7);
    padding: 0.35rem 0.75rem;
    font-size: 0.82rem;
  }
  button.small-btn {
    padding: 0.2rem 0.55rem;
    font-size: 0.76rem;
  }
  button.secondary.recording {
    border-color: var(--zf-accent);
    background: color-mix(in srgb, var(--zf-accent) 24%, #27272a);
  }
  .saved {
    color: #4ade80;
    font-size: 0.9rem;
  }
  .error-note {
    color: #f87171;
    font-size: 0.8rem;
    margin: 0.25rem 0 0;
  }
  .muted {
    color: var(--zf-muted, #a1a1aa);
    font-size: 0.78rem;
    margin: 0;
  }
  :global(:focus-visible) {
    outline: 2px solid var(--zf-focus, var(--zf-accent));
    outline-offset: 2px;
  }
</style>
