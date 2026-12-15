import { settings } from "./stores/index.svelte.ts";

export type SupportedLocale = "en" | "pt-BR";

const en = {
  // Common
  "app.name": "ZeroFlow",
  "common.ok": "OK",
  "common.cancel": "Cancel",
  "common.save": "Save",
  "common.close": "Close",
  "common.copy": "Copy",
  "common.copied": "Copied",
  "common.delete": "Delete",
  "common.restore": "Restore",
  "common.export": "Export",
  "common.import": "Import",
  "common.search": "Search",
  "common.loading": "Loading...",
  "common.error": "Error",
  "common.retry": "Retry",
  "common.confirm": "Confirm",
  "common.clear": "Clear",
  "common.edit": "Edit",
  "common.apply": "Apply",
  "common.reset": "Reset",
  "common.enabled": "Enabled",
  "common.disabled": "Disabled",
  "common.original": "Original",
  "common.edited": "Edited",
  "common.none": "None",
  "common.yes": "Yes",
  "common.no": "No",

  // Capture & Overlay
  "capture.lasso": "Freehand lasso",
  "capture.rect": "Rectangle",
  "capture.aspectFree": "Free",
  "capture.aspect1x1": "1:1",
  "capture.aspect4x3": "4:3",
  "capture.aspect16x9": "16:9",
  "capture.repeatRegion": "Repeat last region",
  "capture.delayed": "Delayed capture",
  "capture.delayedCountdown": "Capturing in {seconds}s...",
  "capture.window": "Capture window",
  "capture.monitor": "Monitor",
  "capture.diagnostics": "Capture diagnostics",
  "capture.reconnect": "Reconnect backend",
  "capture.recentFrames": "Recent frames",
  "capture.compareFrames": "Compare frames",
  "capture.dimensions": "{width} x {height} px",
  "capture.a11ySelected": "Selected region {width} by {height} pixels at {x}, {y}.",
  "capture.a11yMoved": "Moved selection to {x}, {y} ({width} by {height} pixels).",
  "capture.a11yResized": "Resized selection to {width} by {height} pixels.",
  "capture.portalBackend": "Backend: {backend} ({session})",
  "capture.permissionError": "Screen capture permission denied or unavailable.",

  // Annotations & Image Export
  "edit.annotate": "Annotate",
  "edit.arrow": "Arrow",
  "edit.rect": "Rectangle",
  "edit.opaqueMask": "Opaque mask",
  "edit.stepMarker": "Step marker",
  "edit.detectPii": "Detect PII",
  "edit.piiFoundOne": "{count} sensitive item detected",
  "edit.piiFoundMany": "{count} sensitive items detected",
  "edit.reviewBeforeSend": "Review redacted preview before sending",
  "edit.rotateLeft": "Rotate left",
  "edit.rotateRight": "Rotate right",
  "edit.flipH": "Flip horizontal",
  "edit.flipV": "Flip vertical",
  "edit.format": "Format",
  "edit.quality": "Quality",
  "edit.exportPdf": "Export PDF",
  "edit.pdfPageSize": "Page size",
  "edit.pdfMargins": "Margins (mm)",
  "edit.pdfSearchable": "Searchable PDF",
  "edit.pdfBilingual": "Bilingual PDF",
  "edit.pdfMultipage": "Multipage PDF",
  "edit.filenameTemplate": "Filename template",
  "edit.compareToggle": "Toggle original / edited",
  "edit.perspectiveWarp": "Perspective correction",

  // OCR
  "ocr.recognize": "Recognize text",
  "ocr.languages": "OCR languages",
  "ocr.manageLanguages": "Manage OCR language packs",
  "ocr.missingPackageHint": "Install package {pkg} to enable {language}.",
  "ocr.preprocess": "Preprocess text",
  "ocr.contrast": "Contrast",
  "ocr.threshold": "Threshold",
  "ocr.invert": "Invert colors",
  "ocr.deskew": "Deskew lines",
  "ocr.extractTable": "Extract table",
  "ocr.exportCsv": "Export CSV",
  "ocr.exportTsv": "Export TSV",
  "ocr.copyCode": "Copy code",
  "ocr.lowConfidence": "Low confidence word",
  "ocr.readingOrder": "Reading order",
  "ocr.batchProgress": "Processing {done} of {total} files",
  "ocr.wordCountOne": "{count} word recognized",
  "ocr.wordCountMany": "{count} words recognized",

  // Translation & TTS
  "translate.title": "Translate",
  "translate.bilingual": "Bilingual comparison",
  "translate.sourceLang": "Source language",
  "translate.targetLang": "Target language",
  "translate.retranslateSegment": "Retranslate segment",
  "translate.glossary": "Personal glossary",
  "translate.glossaryRule": "Glossary rule applied",
  "translate.memory": "Translation memory",
  "translate.memoryHit": "Reused from translation memory",
  "translate.offlineAvailable": "Offline translation ready",
  "translate.offlineUnavailable": "Offline translation unavailable",
  "translate.speak": "Read aloud",
  "translate.stopSpeaking": "Stop reading",
  "translate.voice": "Voice",
  "translate.perAppLanguage": "Language by application",
  "translate.editOverlayText": "Edit translated blocks",

  // Search & Privacy
  "search.query": "Search query",
  "search.customEngine": "Custom search engine",
  "search.domainFilter": "Restrict to domain",
  "search.exactPhrase": "Exact phrase",
  "search.multiEngine": "Search multiple engines",
  "search.confirmMulti": "Open {count} search tabs?",
  "search.visualWithContext": "Add context for visual search",
  "search.shareDisclosure": "Data shared with {provider}",
  "search.dataSent": "Data sent: {items}",
  "search.intermediaries": "Intermediaries: {items}",
  "search.selfHostedUrl": "Self-hosted visual search URL",
  "search.similarLocal": "Similar local captures",
  "search.providerBlocked": "Provider {provider} is blocked by policy.",
  "search.providerConfirm": "Confirm sending data to {provider}?",

  // Library
  "library.title": "Capture library",
  "library.enablePrompt": "Enable local capture history to archive and search screenshots.",
  "library.searchPlaceholder": "Search recognized text, tags, or title...",
  "library.tags": "Tags",
  "library.collections": "Collections",
  "library.favorites": "Favorites",
  "library.retention": "Retention policy",
  "library.duplicateWarning": "An identical capture already exists in the library.",
  "library.trash": "Trash",
  "library.backup": "Backup library",
  "library.restore": "Restore backup",
  "library.reopenInEditor": "Reopen in editor",
  "library.exportMarkdown": "Export Markdown",
  "library.namedFolders": "Named folders",
  "library.syncConflicts": "Sync conflicts",
  "library.batchExport": "Batch export",
  "library.itemCountZero": "No captures",
  "library.itemCountOne": "{count} capture",
  "library.itemCountMany": "{count} captures",

  // Recipes & Command Palette
  "recipes.title": "Capture recipes",
  "recipes.quickActions": "Quick actions",
  "recipes.profile": "Profile",
  "recipes.commandPalettePlaceholder": "Type a command or recipe...",
  "recipes.noCommands": "No matching commands",
  "recipes.recurringTimer": "Recurring capture timer",
  "recipes.stopTimer": "Stop timer",
  "recipes.importImage": "Import image",
  "recipes.pasteClipboard": "Paste from clipboard",

  // Commands
  "cmd.captureRegion": "Capture region",
  "cmd.repeatLastRegion": "Repeat last region",
  "cmd.captureFullscreen": "Select full screen",
  "cmd.captureDelayed": "Delayed capture (3s)",
  "cmd.captureWindow": "Capture window",
  "cmd.copyImage": "Copy image",
  "cmd.saveImage": "Save image",
  "cmd.maskPii": "Detect and mask PII",
  "cmd.compareOriginal": "Compare with original",
  "cmd.exportPdf": "Export PDF",
  "cmd.ocr": "Recognize text (OCR)",
  "cmd.ocrTable": "Extract table as CSV/TSV",
  "cmd.ocrCode": "Copy formatted code block",
  "cmd.translateText": "Translate text",
  "cmd.translateImage": "Translate text on image",
  "cmd.ttsSpeak": "Read text aloud (TTS)",
  "cmd.searchVisual": "Visual search",
  "cmd.searchMulti": "Search multiple engines",
  "cmd.saveToLibrary": "Save to local library",
  "cmd.exportMarkdown": "Export Markdown note",
  "cmd.scanQr": "Scan QR & barcodes",
  "cmd.recognizeMusic": "Identify music",
  "cmd.openSettings": "Open settings",
  "cmd.toggleHighContrast": "Toggle high contrast",

  // Built-in recipes
  "recipe.recipe-ocr-copy": "Capture -> OCR -> Copy text",
  "recipe.recipe-ocr-translate": "Capture -> OCR -> Translate",
  "recipe.recipe-redact-copy": "Capture -> Mask PII -> Copy image",
  "recipe.recipe-table-csv": "Capture -> Table -> Copy CSV",
  "recipe.recipe-study-markdown": "Study -> OCR -> Library & Markdown",
  "recipe.recipe-qr-scan": "Capture -> Scan codes",

  // Accessibility & Settings
  "settings.title": "Settings",
  "settings.language": "Interface language",
  "settings.languageAuto": "System default",
  "settings.highContrast": "High contrast theme",
  "settings.reducedMotion": "Reduce motion",
  "settings.uiScale": "Interface scale",
  "settings.toolbarOrder": "Toolbar action order",
  "settings.shortcutPractice": "Interactive shortcut guide",
  "settings.shortcutConflict": "Shortcut conflict detected",
  "settings.profiles": "Configuration profiles",
  "settings.importProfile": "Import profile",
  "settings.exportProfile": "Export profile",
  "settings.autostart": "Start automatically with session",
  "settings.audioSource": "Preferred audio source",
  "settings.saved": "Settings saved",

  // QR & Music
  "qr.multiDetectedOne": "{count} code detected",
  "qr.multiDetectedMany": "{count} codes detected",
  "qr.structuredPreview": "Code preview",
  "qr.barcode": "Barcode",
  "qr.generate": "Generate QR code",
  "qr.wifiConnect": "Wi-Fi network: {ssid}",
  "music.identify": "Identify music",
  "music.fromFile": "Identify from audio file",
  "music.audioSource": "Audio monitor source",
  "music.favorite": "Favorite track",
  "music.tags": "Track tags",
  "music.exportCsv": "Export CSV",
  "music.exportM3u": "Export M3U playlist",
  "music.historyCleared": "Music history cleared",
} as const;

export type TranslationKey = keyof typeof en;

const ptBR: Record<TranslationKey, string> = {
  // Common
  "app.name": "ZeroFlow",
  "common.ok": "OK",
  "common.cancel": "Cancelar",
  "common.save": "Salvar",
  "common.close": "Fechar",
  "common.copy": "Copiar",
  "common.copied": "Copiado",
  "common.delete": "Excluir",
  "common.restore": "Restaurar",
  "common.export": "Exportar",
  "common.import": "Importar",
  "common.search": "Buscar",
  "common.loading": "Carregando...",
  "common.error": "Erro",
  "common.retry": "Tentar novamente",
  "common.confirm": "Confirmar",
  "common.clear": "Limpar",
  "common.edit": "Editar",
  "common.apply": "Aplicar",
  "common.reset": "Redefinir",
  "common.enabled": "Ativado",
  "common.disabled": "Desativado",
  "common.original": "Original",
  "common.edited": "Editado",
  "common.none": "Nenhum",
  "common.yes": "Sim",
  "common.no": "Nao",

  // Capture & Overlay
  "capture.lasso": "Laco livre",
  "capture.rect": "Retangulo",
  "capture.aspectFree": "Livre",
  "capture.aspect1x1": "1:1",
  "capture.aspect4x3": "4:3",
  "capture.aspect16x9": "16:9",
  "capture.repeatRegion": "Repetir ultima regiao",
  "capture.delayed": "Captura com atraso",
  "capture.delayedCountdown": "Capturando em {seconds}s...",
  "capture.window": "Capturar janela",
  "capture.monitor": "Monitor",
  "capture.diagnostics": "Diagnostico de captura",
  "capture.reconnect": "Reconectar backend",
  "capture.recentFrames": "Quadros recentes",
  "capture.compareFrames": "Comparar quadros",
  "capture.dimensions": "{width} x {height} px",
  "capture.a11ySelected": "Regiao selecionada de {width} por {height} pixels em {x}, {y}.",
  "capture.a11yMoved": "Selecao movida para {x}, {y} ({width} por {height} pixels).",
  "capture.a11yResized": "Selecao redimensionada para {width} por {height} pixels.",
  "capture.portalBackend": "Backend: {backend} ({session})",
  "capture.permissionError": "Permissao de captura de tela negada ou indisponivel.",

  // Annotations & Image Export
  "edit.annotate": "Anotar",
  "edit.arrow": "Seta",
  "edit.rect": "Retangulo",
  "edit.opaqueMask": "Mascara opaca",
  "edit.stepMarker": "Marcador de passo",
  "edit.detectPii": "Detectar dados pessoais",
  "edit.piiFoundOne": "{count} dado sensivel detectado",
  "edit.piiFoundMany": "{count} dados sensiveis detectados",
  "edit.reviewBeforeSend": "Revise a imagem mascarada antes de enviar",
  "edit.rotateLeft": "Girar para a esquerda",
  "edit.rotateRight": "Girar para a direita",
  "edit.flipH": "Espelhar na horizontal",
  "edit.flipV": "Espelhar na vertical",
  "edit.format": "Formato",
  "edit.quality": "Qualidade",
  "edit.exportPdf": "Exportar PDF",
  "edit.pdfPageSize": "Tamanho da pagina",
  "edit.pdfMargins": "Margens (mm)",
  "edit.pdfSearchable": "PDF pesquisavel",
  "edit.pdfBilingual": "PDF bilingue",
  "edit.pdfMultipage": "PDF multipagina",
  "edit.filenameTemplate": "Modelo de nome",
  "edit.compareToggle": "Alternar original / editado",
  "edit.perspectiveWarp": "Correcao de perspectiva",

  // OCR
  "ocr.recognize": "Reconhecer texto",
  "ocr.languages": "Idiomas do OCR",
  "ocr.manageLanguages": "Gerenciar pacotes de OCR",
  "ocr.missingPackageHint": "Instale o pacote {pkg} para habilitar {language}.",
  "ocr.preprocess": "Pre-processar texto",
  "ocr.contrast": "Contraste",
  "ocr.threshold": "Limiar",
  "ocr.invert": "Inverter cores",
  "ocr.deskew": "Corrigir inclinacao",
  "ocr.extractTable": "Extrair tabela",
  "ocr.exportCsv": "Exportar CSV",
  "ocr.exportTsv": "Exportar TSV",
  "ocr.copyCode": "Copiar codigo",
  "ocr.lowConfidence": "Palavra com baixa confianca",
  "ocr.readingOrder": "Ordem de leitura",
  "ocr.batchProgress": "Processando {done} de {total} arquivos",
  "ocr.wordCountOne": "{count} palavra reconhecida",
  "ocr.wordCountMany": "{count} palavras reconhecidas",

  // Translation & TTS
  "translate.title": "Traduzir",
  "translate.bilingual": "Comparacao bilingue",
  "translate.sourceLang": "Idioma de origem",
  "translate.targetLang": "Idioma de destino",
  "translate.retranslateSegment": "Retraduzir trecho",
  "translate.glossary": "Glossario pessoal",
  "translate.glossaryRule": "Regra do glossario aplicada",
  "translate.memory": "Memoria de traducoes",
  "translate.memoryHit": "Reaproveitado da memoria de traducoes",
  "translate.offlineAvailable": "Traducao offline disponivel",
  "translate.offlineUnavailable": "Traducao offline indisponivel",
  "translate.speak": "Ler em voz alta",
  "translate.stopSpeaking": "Parar leitura",
  "translate.voice": "Voz",
  "translate.perAppLanguage": "Idioma por aplicativo",
  "translate.editOverlayText": "Editar blocos traduzidos",

  // Search & Privacy
  "search.query": "Consulta de busca",
  "search.customEngine": "Buscador personalizado",
  "search.domainFilter": "Restringir a um dominio",
  "search.exactPhrase": "Correspondencia exata",
  "search.multiEngine": "Buscar em varios destinos",
  "search.confirmMulti": "Abrir {count} abas de busca?",
  "search.visualWithContext": "Adicionar contexto a busca visual",
  "search.shareDisclosure": "Dados compartilhados com {provider}",
  "search.dataSent": "Dados enviados: {items}",
  "search.intermediaries": "Intermediarios: {items}",
  "search.selfHostedUrl": "URL de busca visual auto-hospedada",
  "search.similarLocal": "Capturas locais semelhantes",
  "search.providerBlocked": "O provedor {provider} esta bloqueado pela politica.",
  "search.providerConfirm": "Confirmar envio de dados para {provider}?",

  // Library
  "library.title": "Biblioteca de capturas",
  "library.enablePrompt": "Ative o historico local para arquivar e pesquisar capturas.",
  "library.searchPlaceholder": "Buscar por texto OCR, etiquetas ou titulo...",
  "library.tags": "Etiquetas",
  "library.collections": "Colecoes",
  "library.favorites": "Favoritos",
  "library.retention": "Politica de retencao",
  "library.duplicateWarning": "Ja existe uma captura identica na biblioteca.",
  "library.trash": "Lixeira",
  "library.backup": "Fazer backup da biblioteca",
  "library.restore": "Restaurar backup",
  "library.reopenInEditor": "Reabrir no editor",
  "library.exportMarkdown": "Exportar Markdown",
  "library.namedFolders": "Pastas nomeadas",
  "library.syncConflicts": "Conflitos de sincronizacao",
  "library.batchExport": "Exportacao em lote",
  "library.itemCountZero": "Nenhuma captura",
  "library.itemCountOne": "{count} captura",
  "library.itemCountMany": "{count} capturas",

  // Recipes & Command Palette
  "recipes.title": "Receitas de captura",
  "recipes.quickActions": "Acoes rapidas",
  "recipes.profile": "Perfil",
  "recipes.commandPalettePlaceholder": "Digite um comando ou receita...",
  "recipes.noCommands": "Nenhum comando encontrado",
  "recipes.recurringTimer": "Temporizador de captura recorrente",
  "recipes.stopTimer": "Parar temporizador",
  "recipes.importImage": "Importar imagem",
  "recipes.pasteClipboard": "Colar da area de transferencia",

  // Commands
  "cmd.captureRegion": "Capturar regiao",
  "cmd.repeatLastRegion": "Repetir ultima regiao",
  "cmd.captureFullscreen": "Selecionar tela inteira",
  "cmd.captureDelayed": "Captura com atraso (3s)",
  "cmd.captureWindow": "Capturar janela",
  "cmd.copyImage": "Copiar imagem",
  "cmd.saveImage": "Salvar imagem",
  "cmd.maskPii": "Detectar e mascarar dados pessoais",
  "cmd.compareOriginal": "Comparar com original",
  "cmd.exportPdf": "Exportar PDF",
  "cmd.ocr": "Reconhecer texto (OCR)",
  "cmd.ocrTable": "Extrair tabela como CSV/TSV",
  "cmd.ocrCode": "Copiar bloco de codigo",
  "cmd.translateText": "Traduzir texto",
  "cmd.translateImage": "Traduzir texto na imagem",
  "cmd.ttsSpeak": "Ler texto em voz alta (TTS)",
  "cmd.searchVisual": "Busca visual",
  "cmd.searchMulti": "Buscar em varios provedores",
  "cmd.saveToLibrary": "Salvar na biblioteca local",
  "cmd.exportMarkdown": "Exportar nota Markdown",
  "cmd.scanQr": "Ler QR e codigos de barras",
  "cmd.recognizeMusic": "Identificar musica",
  "cmd.openSettings": "Abrir configuracoes",
  "cmd.toggleHighContrast": "Alternar alto contraste",

  // Built-in recipes
  "recipe.recipe-ocr-copy": "Capturar -> OCR -> Copiar texto",
  "recipe.recipe-ocr-translate": "Capturar -> OCR -> Traduzir",
  "recipe.recipe-redact-copy": "Capturar -> Mascarar PII -> Copiar imagem",
  "recipe.recipe-table-csv": "Capturar -> Tabela -> Copiar CSV",
  "recipe.recipe-study-markdown": "Estudo -> OCR -> Biblioteca e Markdown",
  "recipe.recipe-qr-scan": "Capturar -> Ler codigos",

  // Accessibility & Settings
  "settings.title": "Configuracoes",
  "settings.language": "Idioma da interface",
  "settings.languageAuto": "Padrao do sistema",
  "settings.highContrast": "Tema de alto contraste",
  "settings.reducedMotion": "Reduzir animacoes",
  "settings.uiScale": "Escala da interface",
  "settings.toolbarOrder": "Ordem da barra de acoes",
  "settings.shortcutPractice": "Guia interativo de atalhos",
  "settings.shortcutConflict": "Conflito de atalho detectado",
  "settings.profiles": "Perfis de configuracao",
  "settings.importProfile": "Importar perfil",
  "settings.exportProfile": "Exportar perfil",
  "settings.autostart": "Iniciar automaticamente com a sessao",
  "settings.audioSource": "Fonte de audio preferida",
  "settings.saved": "Configuracoes salvas",

  // QR & Music
  "qr.multiDetectedOne": "{count} codigo detectado",
  "qr.multiDetectedMany": "{count} codigos detectados",
  "qr.structuredPreview": "Previa do codigo",
  "qr.barcode": "Codigo de barras",
  "qr.generate": "Gerar codigo QR",
  "qr.wifiConnect": "Rede Wi-Fi: {ssid}",
  "music.identify": "Identificar musica",
  "music.fromFile": "Identificar a partir de arquivo",
  "music.audioSource": "Fonte de monitoramento de audio",
  "music.favorite": "Favoritar faixa",
  "music.tags": "Etiquetas da faixa",
  "music.exportCsv": "Exportar CSV",
  "music.exportM3u": "Exportar playlist M3U",
  "music.historyCleared": "Historico musical limpo",
};

export const dictionaries: Record<SupportedLocale, Record<TranslationKey, string>> = {
  en,
  "pt-BR": ptBR,
};

export function normalizeLocale(tag?: string | null): SupportedLocale {
  const cleaned = tag?.trim().toLowerCase() ?? "";
  if (cleaned.startsWith("pt")) return "pt-BR";
  if (cleaned.startsWith("en")) return "en";
  if (typeof navigator !== "undefined" && navigator.language) {
    if (navigator.language.toLowerCase().startsWith("pt")) return "pt-BR";
  }
  return "en";
}

export function getLocale(): SupportedLocale {
  return normalizeLocale(settings.appLanguageTag);
}

export function hasTranslationKey(key: string): key is TranslationKey {
  return Object.prototype.hasOwnProperty.call(en, key);
}

function interpolate(template: string, params?: Record<string, string | number>): string {
  if (!params) return template;
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (match, name: string) =>
    Object.prototype.hasOwnProperty.call(params, name) ? String(params[name]) : match
  );
}

export function t(
  key: TranslationKey | (string & {}),
  params?: Record<string, string | number>,
  locale?: SupportedLocale
): string {
  const activeLocale = locale ?? getLocale();
  const dict = dictionaries[activeLocale];
  const template = hasTranslationKey(key) ? dict[key] : en[key as TranslationKey] ?? key;
  return interpolate(template, params);
}

export function pluralRule(
  count: number,
  locale: SupportedLocale = getLocale()
): Intl.LDMLPluralRule {
  return new Intl.PluralRules(locale).select(count);
}

export function tp(
  oneKey: TranslationKey,
  otherKey: TranslationKey,
  count: number,
  params?: Record<string, string | number>,
  zeroKey?: TranslationKey,
  locale?: SupportedLocale
): string {
  const activeLocale = locale ?? getLocale();
  if (count === 0 && zeroKey) {
    return t(zeroKey, { count: formatNumber(count, undefined, activeLocale), ...params }, activeLocale);
  }
  const rule = pluralRule(count, activeLocale);
  const chosenKey = rule === "one" ? oneKey : otherKey;
  return t(chosenKey, { count: formatNumber(count, undefined, activeLocale), ...params }, activeLocale);
}

export function formatNumber(
  value: number,
  options?: Intl.NumberFormatOptions,
  locale: SupportedLocale = getLocale()
): string {
  return new Intl.NumberFormat(locale, options).format(value);
}

export function formatDate(
  value: Date | number | string,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium", timeStyle: "short" },
  locale: SupportedLocale = getLocale()
): string {
  const date = value instanceof Date ? value : new Date(value);
  return new Intl.DateTimeFormat(locale, options).format(date);
}

export function formatBytes(bytes: number, locale: SupportedLocale = getLocale()): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return `0 B`;
  const units = ["B", "KB", "MB", "GB"] as const;
  const idx = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  const scaled = bytes / 1024 ** idx;
  const decimals = idx === 0 ? 0 : scaled < 10 ? 1 : 0;
  return `${formatNumber(scaled, { maximumFractionDigits: decimals }, locale)} ${units[idx]}`;
}

export function formatDimensions(
  width: number,
  height: number,
  locale: SupportedLocale = getLocale()
): string {
  return t(
    "capture.dimensions",
    {
      width: formatNumber(Math.round(width), undefined, locale),
      height: formatNumber(Math.round(height), undefined, locale),
    },
    locale
  );
}

export function formatList(
  items: readonly string[],
  type: Intl.ListFormatType = "conjunction",
  locale: SupportedLocale = getLocale()
): string {
  if (items.length === 0) return "";
  return new Intl.ListFormat(locale, { style: "long", type }).format(items);
}
