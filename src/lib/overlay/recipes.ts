export type RecipeStepKind =
  | "capture_region"
  | "capture_last_region"
  | "capture_fullscreen"
  | "capture_window"
  | "apply_pii_masks"
  | "ocr"
  | "ocr_table"
  | "ocr_code"
  | "translate_text"
  | "translate_image"
  | "scan_qr"
  | "copy_text"
  | "copy_image"
  | "save_image"
  | "save_to_folder"
  | "save_to_library"
  | "export_pdf"
  | "export_markdown"
  | "search_visual"
  | "search_text"
  | "tts_speak";

export interface CaptureRecipe {
  id: string;
  name: string;
  description?: string;
  steps: RecipeStepKind[];
  shortcut: string;
  profileId: string;
  profile?: string | null;
  enabled?: boolean;
}

export interface QuickActionBinding {
  id: string;
  label: string;
  shortcut: string;
  action: string;
  enabled: boolean;
}

export const DEFAULT_QUICK_ACTIONS: QuickActionBinding[] = [
  { id: "qa-copy-image", label: "Copy image", action: "copy_image", shortcut: "Ctrl+C", enabled: true },
  { id: "qa-save-image", label: "Save image", action: "save_image", shortcut: "Ctrl+S", enabled: true },
  { id: "qa-copy-text", label: "Copy text", action: "copy_text", shortcut: "Ctrl+Shift+C", enabled: true },
  { id: "qa-translate", label: "Translate", action: "translate_text", shortcut: "Ctrl+T", enabled: true },
];

export const DEFAULT_RECIPES: CaptureRecipe[] = [
  {
    id: "recipe-ocr-copy",
    name: "Capture -> OCR -> Copy text",
    description: "Recognize text in the selected region and copy it to the clipboard.",
    steps: ["capture_region", "ocr", "copy_text"],
    shortcut: "Ctrl+Shift+O",
    profileId: "default",
    enabled: true,
  },
  {
    id: "recipe-ocr-translate",
    name: "Capture -> OCR -> Translate",
    description: "Recognize text and translate it into your configured target language.",
    steps: ["capture_region", "ocr", "translate_text"],
    shortcut: "Ctrl+Shift+T",
    profileId: "default",
    enabled: true,
  },
  {
    id: "recipe-redact-copy",
    name: "Capture -> Mask PII -> Copy image",
    description: "Detect emails/phones, apply opaque masks, and copy the redacted image.",
    steps: ["capture_region", "apply_pii_masks", "copy_image"],
    shortcut: "Ctrl+Shift+M",
    profileId: "work",
    enabled: true,
  },
  {
    id: "recipe-table-csv",
    name: "Capture -> Table -> Copy CSV",
    description: "Extract tabular text and copy it formatted as CSV.",
    steps: ["capture_region", "ocr_table", "copy_text"],
    shortcut: "",
    profileId: "work",
    enabled: true,
  },
  {
    id: "recipe-study-markdown",
    name: "Study -> OCR -> Library & Markdown",
    description: "Archive capture with OCR and export a Markdown note with relative asset links.",
    steps: ["capture_region", "ocr", "save_to_library", "export_markdown"],
    shortcut: "",
    profileId: "study",
    enabled: true,
  },
  {
    id: "recipe-qr-scan",
    name: "Capture -> Scan codes",
    description: "Detect QR and linear barcodes in the selected region.",
    steps: ["capture_region", "scan_qr"],
    shortcut: "",
    profileId: "default",
    enabled: true,
  },
];

export function recipeProfileId(recipe: Pick<CaptureRecipe, "profileId" | "profile">): string {
  return (recipe.profileId || recipe.profile || "default").trim() || "default";
}

export function recipesForProfile(
  recipes: readonly CaptureRecipe[],
  profileId: string
): CaptureRecipe[] {
  const normalized = profileId.trim() || "default";
  const matched = recipes.filter((r) => {
    const rp = recipeProfileId(r);
    return r.enabled !== false && (rp === normalized || rp === "default");
  });
  // Put recipes owned by the exact active profile ahead of shared default ones.
  return matched.sort((a, b) => {
    const aExact = recipeProfileId(a) === normalized ? 0 : 1;
    const bExact = recipeProfileId(b) === normalized ? 0 : 1;
    return aExact - bExact;
  });
}

export function normalizeShortcut(shortcut: string): string {
  return shortcut
    .split("+")
    .map((part) => part.trim().toLowerCase())
    .filter(Boolean)
    .sort()
    .join("+");
}

export function findRecipeByShortcut(
  recipes: readonly CaptureRecipe[],
  shortcut: string,
  profileId = "default"
): CaptureRecipe | undefined {
  const target = normalizeShortcut(shortcut);
  if (!target) return undefined;
  return recipesForProfile(recipes, profileId).find(
    (r) => normalizeShortcut(r.shortcut) === target
  );
}

export function validateRecipe(recipe: CaptureRecipe): string[] {
  const errors: string[] = [];
  if (!recipe.id.trim()) errors.push("Recipe id is required");
  if (!recipe.name.trim()) errors.push("Recipe name is required");
  if (!Array.isArray(recipe.steps) || recipe.steps.length === 0) {
    errors.push("Recipe must contain at least one step");
  }
  return errors;
}

export type CommandCategory =
  | "capture"
  | "edit"
  | "ocr"
  | "translate"
  | "search"
  | "library"
  | "media"
  | "recipe"
  | "system";

export interface CommandContext {
  windowKind: "overlay" | "settings" | "music" | "library" | "editor";
  hasSelection?: boolean;
  hasImage?: boolean;
  hasOcrText?: boolean;
  profileId?: string;
  runAction?: (actionId: string, payload?: unknown) => void | Promise<void>;
}

export interface CommandPaletteAction {
  id: string;
  labelKey: string;
  fallbackLabel: string;
  category: CommandCategory;
  shortcut?: string;
  keywords: string[];
  when?: (ctx: CommandContext) => boolean;
  execute: (ctx: CommandContext) => void | Promise<void>;
}

const CORE_COMMANDS: CommandPaletteAction[] = [
  {
    id: "capture.region",
    labelKey: "cmd.captureRegion",
    fallbackLabel: "Capture region",
    category: "capture",
    keywords: ["capture", "lasso", "rect", "select", "recorte", "capturar"],
    when: (ctx) => ctx.windowKind === "overlay",
    execute: (ctx) => ctx.runAction?.("capture.region"),
  },
  {
    id: "capture.repeatLast",
    labelKey: "cmd.repeatLastRegion",
    fallbackLabel: "Repeat last region",
    category: "capture",
    shortcut: "Ctrl+R",
    keywords: ["repeat", "last", "region", "repetir", "regiao"],
    when: (ctx) => ctx.windowKind === "overlay",
    execute: (ctx) => ctx.runAction?.("capture.repeatLast"),
  },
  {
    id: "capture.fullscreen",
    labelKey: "cmd.captureFullscreen",
    fallbackLabel: "Select full screen",
    category: "capture",
    shortcut: "Ctrl+A",
    keywords: ["fullscreen", "monitor", "tela inteira"],
    when: (ctx) => ctx.windowKind === "overlay",
    execute: (ctx) => ctx.runAction?.("capture.fullscreen"),
  },
  {
    id: "capture.delayed3s",
    labelKey: "cmd.captureDelayed",
    fallbackLabel: "Delayed capture (3s)",
    category: "capture",
    keywords: ["delay", "timer", "countdown", "atraso"],
    execute: (ctx) => ctx.runAction?.("capture.delayed3s", { delayMs: 3000 }),
  },
  {
    id: "capture.window",
    labelKey: "cmd.captureWindow",
    fallbackLabel: "Capture window",
    category: "capture",
    keywords: ["window", "janela", "portal"],
    execute: (ctx) => ctx.runAction?.("capture.window"),
  },
  {
    id: "edit.copyImage",
    labelKey: "cmd.copyImage",
    fallbackLabel: "Copy image",
    category: "edit",
    shortcut: "Ctrl+C",
    keywords: ["copy", "clipboard", "image", "copiar"],
    when: (ctx) => Boolean(ctx.hasImage || ctx.hasSelection),
    execute: (ctx) => ctx.runAction?.("edit.copyImage"),
  },
  {
    id: "edit.saveImage",
    labelKey: "cmd.saveImage",
    fallbackLabel: "Save image",
    category: "edit",
    shortcut: "Ctrl+S",
    keywords: ["save", "export", "png", "jpeg", "webp", "salvar"],
    when: (ctx) => Boolean(ctx.hasImage || ctx.hasSelection),
    execute: (ctx) => ctx.runAction?.("edit.saveImage"),
  },
  {
    id: "edit.maskPii",
    labelKey: "cmd.maskPii",
    fallbackLabel: "Detect and mask PII",
    category: "edit",
    keywords: ["pii", "mask", "redact", "privacy", "mascara", "dados pessoais"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("edit.maskPii"),
  },
  {
    id: "edit.compareOriginal",
    labelKey: "cmd.compareOriginal",
    fallbackLabel: "Compare with original",
    category: "edit",
    keywords: ["compare", "diff", "original", "comparar"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("edit.compareOriginal"),
  },
  {
    id: "edit.exportPdf",
    labelKey: "cmd.exportPdf",
    fallbackLabel: "Export PDF",
    category: "edit",
    keywords: ["pdf", "export", "document", "searchable"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("edit.exportPdf"),
  },
  {
    id: "ocr.recognize",
    labelKey: "cmd.ocr",
    fallbackLabel: "Recognize text (OCR)",
    category: "ocr",
    keywords: ["ocr", "text", "extract", "texto", "reconhecer"],
    when: (ctx) => Boolean(ctx.hasImage || ctx.hasSelection),
    execute: (ctx) => ctx.runAction?.("ocr.recognize"),
  },
  {
    id: "ocr.extractTable",
    labelKey: "cmd.ocrTable",
    fallbackLabel: "Extract table as CSV/TSV",
    category: "ocr",
    keywords: ["table", "csv", "tsv", "tabela", "grid"],
    when: (ctx) => Boolean(ctx.hasImage || ctx.hasOcrText),
    execute: (ctx) => ctx.runAction?.("ocr.extractTable"),
  },
  {
    id: "ocr.copyCode",
    labelKey: "cmd.ocrCode",
    fallbackLabel: "Copy formatted code block",
    category: "ocr",
    keywords: ["code", "indent", "codigo", "snippet"],
    when: (ctx) => Boolean(ctx.hasOcrText),
    execute: (ctx) => ctx.runAction?.("ocr.copyCode"),
  },
  {
    id: "translate.text",
    labelKey: "cmd.translateText",
    fallbackLabel: "Translate text",
    category: "translate",
    shortcut: "Ctrl+T",
    keywords: ["translate", "bilingual", "traduzir", "idioma"],
    when: (ctx) => Boolean(ctx.hasOcrText || ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("translate.text"),
  },
  {
    id: "translate.image",
    labelKey: "cmd.translateImage",
    fallbackLabel: "Translate text on image",
    category: "translate",
    keywords: ["translate image", "overlay", "traduzir imagem"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("translate.image"),
  },
  {
    id: "translate.speak",
    labelKey: "cmd.ttsSpeak",
    fallbackLabel: "Read text aloud (TTS)",
    category: "translate",
    keywords: ["tts", "speak", "read aloud", "voz", "ler"],
    when: (ctx) => Boolean(ctx.hasOcrText),
    execute: (ctx) => ctx.runAction?.("translate.speak"),
  },
  {
    id: "search.visual",
    labelKey: "cmd.searchVisual",
    fallbackLabel: "Visual search",
    category: "search",
    keywords: ["search", "lens", "visual", "busca", "imagem"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("search.visual"),
  },
  {
    id: "search.multi",
    labelKey: "cmd.searchMulti",
    fallbackLabel: "Search multiple engines",
    category: "search",
    keywords: ["multi", "search", "engines", "buscadores"],
    when: (ctx) => Boolean(ctx.hasOcrText),
    execute: (ctx) => ctx.runAction?.("search.multi"),
  },
  {
    id: "library.save",
    labelKey: "cmd.saveToLibrary",
    fallbackLabel: "Save to local library",
    category: "library",
    keywords: ["library", "archive", "history", "biblioteca", "salvar"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("library.save"),
  },
  {
    id: "library.exportMarkdown",
    labelKey: "cmd.exportMarkdown",
    fallbackLabel: "Export Markdown note",
    category: "library",
    keywords: ["markdown", "md", "note", "nota"],
    when: (ctx) => Boolean(ctx.hasImage || ctx.windowKind === "library"),
    execute: (ctx) => ctx.runAction?.("library.exportMarkdown"),
  },
  {
    id: "media.scanQr",
    labelKey: "cmd.scanQr",
    fallbackLabel: "Scan QR & barcodes",
    category: "media",
    keywords: ["qr", "barcode", "ean", "upc", "codigo"],
    when: (ctx) => Boolean(ctx.hasImage),
    execute: (ctx) => ctx.runAction?.("media.scanQr"),
  },
  {
    id: "media.recognizeMusic",
    labelKey: "cmd.recognizeMusic",
    fallbackLabel: "Identify music",
    category: "media",
    keywords: ["music", "shazam", "audio", "musica"],
    execute: (ctx) => ctx.runAction?.("media.recognizeMusic"),
  },
  {
    id: "system.openSettings",
    labelKey: "cmd.openSettings",
    fallbackLabel: "Open settings",
    category: "system",
    shortcut: "Ctrl+,",
    keywords: ["settings", "preferences", "configuracoes"],
    execute: (ctx) => ctx.runAction?.("system.openSettings"),
  },
  {
    id: "system.toggleHighContrast",
    labelKey: "cmd.toggleHighContrast",
    fallbackLabel: "Toggle high contrast",
    category: "system",
    keywords: ["a11y", "contrast", "alto contraste", "accessibility"],
    execute: (ctx) => ctx.runAction?.("system.toggleHighContrast"),
  },
];

export function buildDefaultCommandRegistry(
  recipes: readonly CaptureRecipe[] = DEFAULT_RECIPES
): CommandPaletteAction[] {
  const recipeActions: CommandPaletteAction[] = recipes
    .filter((r) => r.enabled !== false)
    .map((recipe) => ({
      id: `recipe.${recipe.id}`,
      labelKey: `recipe.${recipe.id}`,
      fallbackLabel: recipe.name,
      category: "recipe",
      shortcut: recipe.shortcut || undefined,
      keywords: [
        "recipe",
        "receita",
        recipe.name,
        recipeProfileId(recipe),
        ...recipe.steps,
      ],
      when: (ctx) =>
        !ctx.profileId ||
        recipeProfileId(recipe) === "default" ||
        recipeProfileId(recipe) === ctx.profileId,
      execute: (ctx) => ctx.runAction?.("recipe.run", recipe),
    }));

  return [...CORE_COMMANDS, ...recipeActions];
}

export function filterCommands(
  actions: readonly CommandPaletteAction[],
  query: string,
  ctx?: CommandContext,
  translateLabel?: (key: string, fallback: string) => string
): CommandPaletteAction[] {
  const q = query.trim().toLowerCase();
  const visible = ctx ? actions.filter((a) => !a.when || a.when(ctx)) : [...actions];
  if (!q) return visible;

  const scored: { action: CommandPaletteAction; score: number }[] = [];
  for (const action of visible) {
    const label = (translateLabel ? translateLabel(action.labelKey, action.fallbackLabel) : action.fallbackLabel).toLowerCase();
    const idLower = action.id.toLowerCase();
    const catLower = action.category.toLowerCase();
    const kwMatch = action.keywords.some((k) => k.toLowerCase().includes(q));

    let score = 0;
    if (label.startsWith(q)) score = 4;
    else if (label.includes(q)) score = 3;
    else if (idLower.includes(q) || catLower.includes(q)) score = 2;
    else if (kwMatch) score = 1;

    if (score > 0) {
      scored.push({ action, score });
    }
  }

  scored.sort((a, b) => b.score - a.score || a.action.fallbackLabel.localeCompare(b.action.fallbackLabel));
  return scored.map((s) => s.action);
}
