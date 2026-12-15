<script lang="ts">
  import { onMount } from "svelte";
  import Settings from "./pages/Settings.svelte";
  import Music from "./pages/Music.svelte";
  import { backend } from "./lib/ipc.ts";
  import { t } from "./lib/i18n.ts";
  import { accentCssValue, settings } from "./lib/stores/index.svelte.ts";

  let { mode = "overlay" }: { mode?: string } = $props();

  let accentCss = $derived(accentCssValue(settings.useSystemAccent));
  let uiScale = $derived(
    Number.isFinite(settings.uiScale)
      ? Math.min(2.0, Math.max(0.75, settings.uiScale))
      : 1.0
  );
  let systemReducedMotion = $state(
    typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
      : false
  );
  let effectiveReducedMotion = $derived(Boolean(settings.reducedMotion) || systemReducedMotion);

  onMount(() => {
    void backend
      .getSettings()
      .then((data) => {
        Object.assign(settings, data);
      })
      .catch(() => {});

    if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
      return;
    }
    const mediaQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    systemReducedMotion = mediaQuery.matches;
    const onMotionChange = (event: MediaQueryListEvent) => {
      systemReducedMotion = event.matches;
    };
    mediaQuery.addEventListener("change", onMotionChange);
    return () => {
      mediaQuery.removeEventListener("change", onMotionChange);
    };
  });

  $effect(() => {
    if (typeof document === "undefined") return;
    const root = document.documentElement;
    root.style.setProperty("--zf-accent", accentCss);
    root.style.setProperty("--zf-ui-scale", String(uiScale));
    root.style.setProperty("--zf-motion-duration", effectiveReducedMotion ? "0ms" : "180ms");
    root.style.setProperty("--zf-bg", settings.highContrast ? "#000000" : "#18181b");
    root.style.setProperty("--zf-surface", settings.highContrast ? "#0a0a0a" : "#27272a");
    root.style.setProperty(
      "--zf-surface-elevated",
      settings.highContrast ? "#141414" : "#202124"
    );
    root.style.setProperty("--zf-text", settings.highContrast ? "#ffffff" : "#e4e4e7");
    root.style.setProperty("--zf-muted", settings.highContrast ? "#f4f4f5" : "#a1a1aa");
    root.style.setProperty("--zf-border", settings.highContrast ? "#ffffff" : "#3f3f46");
    root.style.setProperty("--zf-focus", settings.highContrast ? "#ffff00" : accentCss);
    root.style.fontSize = `${Math.round(uiScale * 100)}%`;

    root.classList.toggle("zf-high-contrast", Boolean(settings.highContrast));
    root.classList.toggle("zf-reduced-motion", effectiveReducedMotion);
  });
</script>

<div
  class="zf-app-root"
  class:zf-high-contrast={settings.highContrast}
  class:zf-reduced-motion={effectiveReducedMotion}
  style="--zf-accent: {accentCss}; --zf-ui-scale: {uiScale};"
>
  {#if mode === "overlay"}
    <main class="overlay"></main>
  {:else if mode === "settings"}
    <Settings />
  {:else if mode === "music"}
    <Music />
  {:else}
    <main class="music"><h1>{t("app.name")} - {t("music.identify")}</h1></main>
  {/if}
</div>

<style>
  .zf-app-root {
    min-height: 100vh;
    color: var(--zf-text, #e4e4e7);
  }
  main.overlay {
    position: fixed;
    inset: 0;
    background: transparent;
  }
  main.music {
    padding: 2rem;
    font-family: system-ui, sans-serif;
    color: var(--zf-text, #e0e0e0);
    background: var(--zf-bg, #1a1a1a);
  }
  h1 {
    font-size: 1.25rem;
    font-weight: 600;
  }

  :global(:root.zf-reduced-motion *, :root.zf-reduced-motion *::before, :root.zf-reduced-motion *::after) {
    animation-duration: 0.001ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.001ms !important;
    scroll-behavior: auto !important;
  }

  :global(:root.zf-high-contrast) {
    color-scheme: dark;
  }

  :global(:root.zf-high-contrast :focus-visible) {
    outline: 3px solid var(--zf-focus, #ffff00) !important;
    outline-offset: 2px;
  }

  :global(:root.zf-high-contrast input),
  :global(:root.zf-high-contrast select),
  :global(:root.zf-high-contrast textarea),
  :global(:root.zf-high-contrast button),
  :global(:root.zf-high-contrast .card),
  :global(:root.zf-high-contrast .preview) {
    border-color: var(--zf-border, #ffffff) !important;
  }
</style>
