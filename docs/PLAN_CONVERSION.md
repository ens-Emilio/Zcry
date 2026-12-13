# ZeroFlow - Plano 100% Rust (94.1% C# -> Rust/TS)

> Objetivo: paridade funcional com CircleFlow (ate 0.5.6) + GitHub linguist em 100% Rust/TS.
> Base: 259 arquivos C# / 31.502 linhas em `reference/CTS/` hoje. ZeroFlow usa Rust + Svelte/TS.
> Estrategia: port funcional, nao literal. WPF/WebView2/Win32 nao existem no Linux - Tauri+Svelte+ashpd ja substituem 1:1.
> Convencao do repo: `Program.cs` fino, `CompositionRoot` injecao, sem heranca - mantida aqui.

## 0) Diagnostico atual (o que ja travei e por que)

Lasso invisivel + cursor sem cruz + crash agressivo vieram juntos:
- Lasso sumia porque HMR deixou `mode="crop"` stale e onboarding (`z:100`) roubava pointer. Fix: `z:30` no canvas, dim em `z:1`, onboarding so via Settings, `mode` resetado no `toggle-overlay`, single-point guard (`pts<2` ignora).
- Crash/OMM do Chrome veio de `withTimeout` faltando + `ShazamSignatureGenerator::generate` bloqueando o runtime principal (FFT 2048x128) + `google_translate`/`lens` sem `timeout` HTTP. A musica ficava em `music attempt 4s` sem `peaks` porque o `capture_monitor(12)` trava o `parec` 12s e o segundo `Ctrl+Alt+Z` antipattern duplo fechava o overlay antes do emit. Blindagem: `spawn_blocking` + `tokio::time::timeout` 10s (FFT) / 8s (Shazam network) / 35s outer + `withTimeout` 10-25s no frontend.

## 1) Inventario CTS (por dominio)

| Dominio | Arquivos | Linhas | Destino no ZeroFlow | Estado |
|---------|----------|--------|---------------------|--------|
| `Capture/OverlayVisuals` | 36 | 5.311 | `LassoOverlay.svelte` `TextOverlay.svelte` `Overlay.svelte` + `Ui/PluginPalette.ts` | Paridade funcional + v0.1.1 (pen, glow, system accents) |
| `Capture/OverlayInteractions` | 19 | 3.698 | `Overlay.svelte` handlers + `shazam.rs` `ocr.rs` `qr.rs` | Paridade funcional + v0.1.1 (`Ctrl+A`, Print Screen, pausa) |
| `Capture` raiz | 28 | 3.172 | `capture.rs` `tray.rs` `hotkey.rs` `settings.rs` | Paridade funcional |
| `Search` | 47 | 4.937 | `providers.rs` `search_engines.rs` `search_coordinator.rs` `google_translate.rs` | Paridade funcional + v0.1.1 (AI Mode texto, Lens OCR) |
| `Search/Browser` | - | 1.715 | Tauri `shell::open` / `xdg-open` via portal | Substituido por navegador padrao Linux |
| `Shell` + `SettingsPreview` + `Onboarding` | 36 | 3.998 | `Settings.svelte` `Onboarding.svelte` `lib.rs` tray | Paridade funcional |
| `Ui` + `Effects` | 24 | 3.572 | `PluginPalette.ts` `PluginIcons.ts` + CSS (`:focus-visible`, chips, glow, system accents) | Paridade funcional |
| `MusicRecognition` | 20 | 1.742 | `music/*` `shazam.rs` `music_history.rs` | Paridade funcional + fallback `pw-record` |
| `Translation` | 9 | 747 | `google_translate.rs` `translate_text.rs` | Paridade funcional + `targetLang` + upscale |
| `Interop` | 9 | 1.014 | **Excluir** - `StaDispatcher` `TrayNativeMethods` `WebViewEnvironmentFactory` `NativeMethods` `Win32Clipboard` Win32/COM sem equivalente Linux | Descartado |
| `TextRecognition` | 6 | 434 | `ocr.rs` (leptess / Tesseract) | Paridade funcional |
| `QrCodes` | 1 | - | `qr.rs` (rxing) | Paridade funcional |
| `CompositionRoot` `AppRuntime` `Interop` glue | 3 | ~900 | `tauri::Builder` + `lib.rs` setup | Paridade funcional |

Total mapeado: 31.502 linhas C#. O runtime Linux cobre os fluxos equivalentes em Rust/Svelte/TypeScript.

## 2) O que falta para 100% funcional (nao 100% arquivo-a-arquivo)

Pack funcional = usuario nao sente falta.

### A - Crash/Performance (prioridade 0, aplicado)

| CTS | Para | Feito |
|-----|------|-------|
| `ShazamSignatureGenerator.generate` bloqueando runtime | `spawn_blocking` + 10s timeout + outer 35s em `shazam.rs` | `Well I Wonder - Smiths` validado `rms=0.1014` sem crash |
| `GoogleImageTranslationSigner` `GoogleImageTranslationProtocol` HTTP sem timeout | `reqwest .timeout(10s)` + `tokio::time::timeout 12s` em `google_translate.rs` | `translate challenge ok` sem hang |
| `GoogleLensBrowserOperation` `YandexImagesProvider` warmup sem timeout | `timeout 10s` em `providers.rs` + `reqwest .timeout` | Lens validado `vsrid=CPeY... udm=26` |
| Frontend `await backend.<chip>()` sem race | `withTimeout(ms, label)` 10-25s em `Overlay.svelte` + `showToast timed out` | Aplicado |

Validacao pos-fix: `grep -aE 'zf-fe|zeroflow: (music|lens|translate)' /tmp/zf-dev.log | tail -15` tem que mostrar `Music result: matched/no_match` ou `service_error`, nunca silencio apos `music attempt`.

### B - Search pipeline

| CTS | Para | Arquivos |
|-----|------|----------|
| `Search/SearchCoordinator.cs` (303) + `VisualSearchProviderRouter.cs` (181) + `VisualSearchWorkflow.cs` + `PreparedVisualSearch.cs` + `IOverlaySessionOperation.cs` | `src-tauri/src/search_coordinator.rs` - fila unica, 1 retry transitorio, D-Bus `Notify`, history opcional | `providers.rs`, `search_coordinator.rs`, `lib.rs` |
| `Search/LensPrewarmWorkflow.cs` + `GoogleLensBrowserOperation.cs` (361) + `Browser/*` (607+318) + `GoogleTrafficCheck.cs` + `ImageUploadName.cs` | `LensPrewarmWorkflow` em `providers.rs` warmup; `SearchBrowserHost/View` substituido por `xdg-open` via portal | `providers.rs`, docs |
| `Search/YandexResultUrlPolicy.cs` + `YandexImagesProvider.cs` (128) + `PinterestProvider.cs` (107) `PinterestSimulation.cs` (137) | `providers.rs::search_yandex/search_pinterest` via `0x0.st` + `urlencoding::encode` | `providers.rs` |
| `Search/TextSearchWorkflow.cs` `TextSearchUrlBuilder.cs` `TextSearchBrowserOperation.cs` `TextSearchEngines.cs` (498) | `search_engines.rs` + `open_search` + `engines` array em `Settings.svelte` + text-only AI Mode | `search_engines.rs`, `Settings.svelte`, `Overlay.svelte` |
| `Search/Overlay*Session.cs` x6 (`Ask` `Lens` `Music` `TextSearch` `Widget` `OverlaySessionWorkflow`) | Cobertos por `Overlay.svelte` modes `lasso|crop|text` + `shazam.rs` + `TextOverlay.svelte` | `Overlay.svelte`, `TextOverlay.svelte` |

### C - Capture/Overlay

| CTS | Para | Notas |
|-----|------|-------|
| `OverlayZoomCamera.cs` + `OverlayZoomController.cs` (314) + `LoadingIndicatorVisual.cs` (249) + `AudioWaveformVisual/Dynamics` | `src/lib/overlay/zoom.ts` integrado ao canvas com `drawImage` 2x + clamp de borda e DPR | `zoom.ts` + `Overlay.svelte` |
| `FloatingToolbarLayout.cs` (396) + `FloatingToolbar.cs` + `ActionTray*` + `StateCard*` `SelectionHint*` `ToastTransitions` | `Overlay.svelte` `.chip` + `.search-menu` + `.toast` com transicoes CSS e glow animado de selecao | CSS + `Overlay.svelte` |
| `OverlayWindow.cs` (929) + `OverlayWindowFactory.cs` + `OverlaySession*` + `OverlayCoordinateMapper.cs` | `lib.rs` `WebviewWindowBuilder::new("overlay", ...)` + `OverlaySession` em `stores/index.svelte.ts` | `lib.rs`, `stores/` |
| `SelectionOverlayController.cs` (335) + `TextSelectionOverlayController.cs` (282) + `ImageSelectionOverlayController.cs` (293) | `Overlay.svelte` `onComplete(bounds, path)` + `crop_selection` (bbox) + `Ctrl+A` + caneta no overlay | `Overlay.svelte`, `LassoOverlay.svelte` |
| `PointerGestureRouter.cs` `PointerMonitorCapture.cs` + `LassoPathSampler.cs` `LassoBoundsCalculator.cs` + `OverlayShortcuts.cs` | `lasso.ts` `LassoOverlay.svelte` + `global-shortcut` (incl. `Print Screen` e pausa de hotkeys) + debounce 400ms | `lasso.ts`, `hotkey.rs`, `lib.rs` |
| Restante `Capture` auxiliares | `capture.rs::crop_selection`, `hotkey.rs::copy_image/save_image`, providers menu, `tray.rs::show_toast` | Concluido |

### D - UI/Shell

| CTS | Para |
|-----|------|
| `Ui/PluginPalette.cs` (474) + `Ui/HctColorConverter.cs` (395) + `Ui/Effects/*` + `Ui/Emoji` | `PluginPalette.ts` + acentos de cor do sistema (system accents) e `box-shadow`/CSS |
| `Shell/SettingsPreview/SettingsWindowView.cs` (639) + auxiliares (1.811) | `Settings.svelte` com preview vivo + JSON `settings.json` |
| `Shell/Onboarding` (496) | `Onboarding.svelte` (3 passos, `onboardingCompleted` em `settings.json`, acessivel via Settings) |
| `Shell/AppLifetime.cs` + `PluginRuntimeLifetime.cs` `ShutdownOperations.cs` `AppPaths.cs` `AppDataDirectory.cs` | `lib.rs` `run()` + `tray.rs` + `settings.rs::config_dir()` |
| `Sounds/*` (5) `UiClickSounds` `OverlaySoundCues` | Sons opcionais via WAV em `static/sounds/` respeitando `uiSounds` |

### E - Settings/Infra

| CTS | Para |
|-----|------|
| `Settings/*` (5) + `Updates/ReleaseUpdates.cs` `UpdateService.cs` (Velopack) | `settings.rs` persistido em `$XDG_CONFIG_HOME/zeroflow/settings.json`; sem Velopack no Linux - distribuicao via AppImage/deb (`tauri.conf.json`) |
| `Trigger/*` (3) `HotkeyWindow.cs` `TrayNativeMethods.cs` `WebViewEnvironmentFactory.cs` | `global-shortcut` plugin (portal) + `TrayIconBuilder` + WebKit `WebviewWindowBuilder` |
| `CompositionRoot.cs` (853) | `lib.rs` `tauri::Builder::default().plugin(...).setup(...)` |

### F - O que descartar explicitamente

`Interop/*` (9, 1.014 linhas) - `NativeMethods.cs` `TrayNativeMethods.cs` `Win32Clipboard.cs` `StaDispatcher.cs` `IStaDispatcher.cs` `WebViewEnvironmentFactory.cs` `BrowserDataCleanup.cs` `HotkeyWindow.cs` (Win32 message loop) - sem equivalente Linux. Substituidos por `ashpd` `pipewire` `tray-icon` `global-shortcuts-portal` `wl-copy` `rfd` `gdbus`. Documentado em `docs/ARCHITECTURE.md`.

## 3) Plano de execucao (ordem que minimiza risco)

```
Fase 0 (feito) - Crash guards
  shazam outer 35s + Lens/Translate 12s + withTimeout frontend

Fase 1 (feito) - Limpeza
  `.gitattributes` exclui `reference/CTS/` e `*.cs` do linguist
  `git mv CTS reference/CTS` preserva o historico e remove C# do grafico

Fase 2 (feito) - SearchCoordinator
  `search_coordinator.rs` roteia os quatro provedores e faz no maximo um retry transitorio
  testes unitarios cobrem aliases e politica de retry
  Lens warmup e todos os requests tem timeout

Fase 3 (feito) - Zoom + Translation overlay visual
  `zoom.ts` integrado ao canvas do lasso com clamp de borda e DPR
  traducao textual aparece em painel acessivel e mantem copia para clipboard

Fase 4 (feito) - Settings preview e sons
  Settings inclui preview vivo do lasso, provedor, engine, zoom e limiar
  sons opcionais usam os WAV existentes em `static/sounds/` e respeitam `uiSounds`
  o fluxo legado `translate_selection` foi removido; traducao usa os comandos reais

Fase 5 (feito) - Packaging final
  `tauri.conf.json` gera bundles `deb` e `AppImage`
  `docs/PACKAGING.md` documenta dependencias, build e smoke test
  README inclui badge de linguagens

Fase 6 (feito) - Referencia CTS
  `CTS/` foi movido para `reference/CTS/`; o runtime Linux nao depende de Win32/COM/STA

Fase 7 (v0.1.1) - Paridade CircleFlow 0.5.4-0.5.5 (Overlay, Hotkeys e Captura)
  - Caneta/anotacao no overlay (Overlay pen) e atalho `Ctrl+A` para selecao completa
  - Suporte a `Print Screen` e hotkeys de pausa/retomada de captura
  - Glow animado de selecao e integracao de acentos de cor do sistema (system accents)
  - Fallback `pw-record` (PipeWire nativo) em `music/audio.rs` quando `parec` falha

Fase 8 (v0.1.1) - Paridade CircleFlow 0.5.5-0.5.6 (Traducao, Lens OCR e AI Mode)
  - Seletor persistente de idioma de destino da traducao (`targetLang`)
  - Google Lens OCR e upscale de imagem antes da traducao visual
  - Modo IA somente texto (text-only AI Mode) no fluxo de busca textual

Fase 9 (v0.1.1) - Testes de Fixture e Limites de Plataforma
  - Testes de fixture HTML em `cargo test` para parsing de desafio `mnsUbf` em `google_translate.rs`
  - Suite C# Windows (`tests/` e `reference/CTS/`) mantida apenas como referencia historica; fora de escopo no Linux por depender de `Microsoft.WindowsDesktop.App 9.0`

Fase 10 (v0.1.1) - Privacidade e Release v0.1.1
  - Documentacao de privacidade e tratamento de dados em `docs/PRIVACY.md`
  - Atualizacao de versao para `0.1.1`, `README.md` e bundles AppImage/deb
```

## 4) `.gitattributes` - 100% hoje sem contar a implementacao Windows

Para o grafico refletir somente o runtime Rust/TypeScript/Svelte sem apagar historia:

```
# Windows/C# implementation and compatibility tests are retained as historical reference.
*.cs linguist-vendored=true
*.cs linguist-documentation=true
static/sounds/* linguist-vendored=true
```

Isso cobre `reference/CTS/`, `tests/` e o `Program.cs` legado. Os arquivos continuam no
repositorio para comparacao historica, mas nao entram nas estatisticas de linguagens.
O runtime Linux e contado a partir de Rust e TypeScript/Svelte.

## 5) Checklist de validacao pos-migracao

- [ ] `grep -aE 'zeroflow: (music|translate|lens)' /tmp/zf-dev.log` mostra `done`/`status` para todo `invoked`/`attempt`; requer sessao desktop com audio real
- [ ] `Ctrl+Alt+Z` / `Print Screen` / pausa de hotkey + lasso/pen/glow + `Ctrl+A` validados em compositor desktop real (o compositor headless rejeita virtual keyboard)
- [x] `pnpm tauri build` gera `bundle/deb` + `AppImage` (validado na base v0.1.0; revalidar apos merge da v0.1.1)
- [x] `cargo check` + `cargo test` + `pnpm check` + `pnpm build` verdes na base v0.1.0 (revalidar apos merge final da v0.1.1)
- [x] Binario final iniciou por 5 segundos sem crash; Lens, trace.moe e 0x0.st responderam HTTP 200
- [x] `PROGRESS.md` Phase 0-4 marcados
- [x] `docs/PRIVACY.md` criado e documentacao v0.1.1 atualizada (`README.md`, `docs/PLAN_CONVERSION.md`)
- [ ] Instalacao e smoke test em VM/maquina limpa para v0.1.1
- [-] Suite C# Windows (`tests/`): fora de escopo no Linux (referencia historica; exige `Microsoft.WindowsDesktop.App 9.0` no Windows)

## 6) Riscos conhecidos

- `parec --device=@DEFAULT_MONITOR@` sem PipeWire pulse layer -> `parec spawn: No such device`. Mitigado na v0.1.1 com fallback nativo `pw-record` (PipeWire).
- `amp.shazam.com` rate-limit (`429 retry-after`) - ja tratado, retorna `rate_limited`.
- `translate.google.com/_/TranslateWebserverUi/bscframe` muda `mnsUbf` sem aviso - `read_challenge` coberto com testes de fixture HTML em `cargo test`.
- KWin `always_on_top` + `fullscreen` pode nao ganhar foco sem `set_focus` + 150ms retry ja em `lib.rs` - se perder foco, `Alt+Tab` -> `Ctrl+Alt+Z` resolve.
