<script lang="ts">
  import { tick } from "svelte";
  import {
    buildDefaultCommandRegistry,
    DEFAULT_RECIPES,
    filterCommands,
    type CaptureRecipe,
    type CommandContext,
    type CommandPaletteAction,
  } from "./recipes.ts";
  import { hasTranslationKey, t } from "../i18n.ts";
  import { announceA11y, settings } from "../stores/index.svelte.ts";

  let {
    open = false,
    context,
    recipes = DEFAULT_RECIPES,
    onClose,
    onExecute,
  }: {
    open: boolean;
    context: CommandContext;
    recipes?: readonly CaptureRecipe[];
    onClose: () => void;
    onExecute?: (action: CommandPaletteAction) => void | Promise<void>;
  } = $props();

  let query = $state("");
  let selectedIndex = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();
  let optionEls: (HTMLButtonElement | undefined)[] = [];

  const mergedRecipes = $derived(
    recipes && recipes.length > 0 ? recipes : DEFAULT_RECIPES
  );
  const registry = $derived(buildDefaultCommandRegistry(mergedRecipes));

  function translateLabel(key: string, fallback: string): string {
    return hasTranslationKey(key) ? t(key) : fallback;
  }

  const filtered = $derived(
    filterCommands(registry, query, context, translateLabel)
  );

  $effect(() => {
    if (filtered.length === 0) {
      selectedIndex = 0;
    } else if (selectedIndex >= filtered.length) {
      selectedIndex = filtered.length - 1;
    }
  });

  $effect(() => {
    if (!open) return;
    query = "";
    selectedIndex = 0;
    void tick().then(() => {
      inputEl?.focus();
    });
  });

  function scrollActiveIntoView(index: number) {
    const el = optionEls[index];
    el?.scrollIntoView({ block: "nearest" });
  }

  async function runSelected(action: CommandPaletteAction | undefined) {
    if (!action) return;
    onClose();
    announceA11y(translateLabel(action.labelKey, action.fallbackLabel));
    if (onExecute) {
      await onExecute(action);
    } else {
      await action.execute(context);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key === "ArrowDown") {
      e.preventDefault();
      e.stopPropagation();
      if (filtered.length === 0) return;
      selectedIndex = (selectedIndex + 1) % filtered.length;
      scrollActiveIntoView(selectedIndex);
      return;
    }
    if (e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      if (filtered.length === 0) return;
      selectedIndex = (selectedIndex - 1 + filtered.length) % filtered.length;
      scrollActiveIntoView(selectedIndex);
      return;
    }
    if (e.key === "Home") {
      e.preventDefault();
      selectedIndex = 0;
      scrollActiveIntoView(0);
      return;
    }
    if (e.key === "End") {
      e.preventDefault();
      if (filtered.length === 0) return;
      selectedIndex = filtered.length - 1;
      scrollActiveIntoView(selectedIndex);
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      void runSelected(filtered[selectedIndex]);
    }
  }

  function categoryBadge(cat: CommandPaletteAction["category"]): string {
    return cat.toUpperCase();
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="cp-backdrop"
    class:high-contrast={settings.highContrast}
    class:reduced-motion={settings.reducedMotion}
    style="--zf-ui-scale: {Math.max(0.85, Math.min(1.5, settings.uiScale || 1))};"
    onkeydown={handleKeydown}
    onpointerdown={(e) => {
      e.stopPropagation();
      if (e.target === e.currentTarget) onClose();
    }}
  >
    <div
      class="cp-dialog"
      role="dialog"
      aria-modal="true"
      aria-label={t("recipes.title")}
    >
      <div class="cp-header">
        <span class="cp-kicker">Ctrl+K</span>
        <input
          bind:this={inputEl}
          class="cp-input"
          type="text"
          bind:value={query}
          placeholder={t("recipes.commandPalettePlaceholder")}
          aria-label={t("recipes.commandPalettePlaceholder")}
          aria-controls="cp-listbox"
          aria-activedescendant={filtered[selectedIndex]
            ? `cp-opt-${filtered[selectedIndex].id}`
            : undefined}
        />
        {#if context.profileId}
          <span class="cp-profile">{t("recipes.profile")}: {context.profileId}</span>
        {/if}
        <button
          type="button"
          class="cp-close"
          aria-label={t("common.close")}
          onclick={onClose}
        >
          Esc
        </button>
      </div>

      <div id="cp-listbox" class="cp-list" role="listbox" aria-label={t("recipes.title")}>
        {#if filtered.length === 0}
          <div class="cp-empty">{t("recipes.noCommands")}</div>
        {:else}
          {#each filtered as action, idx (action.id)}
            <button
              bind:this={optionEls[idx]}
              id={`cp-opt-${action.id}`}
              type="button"
              role="option"
              aria-selected={idx === selectedIndex}
              class="cp-item"
              class:selected={idx === selectedIndex}
              onmouseenter={() => (selectedIndex = idx)}
              onclick={() => void runSelected(action)}
            >
              <span class="cp-cat">{categoryBadge(action.category)}</span>
              <span class="cp-label">{translateLabel(action.labelKey, action.fallbackLabel)}</span>
              {#if action.shortcut}
                <kbd class="cp-shortcut">{action.shortcut}</kbd>
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .cp-backdrop {
    position: fixed;
    inset: 0;
    z-index: 120;
    background: rgba(10, 12, 16, 0.62);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: min(14vh, 110px);
    font-size: calc(14px * var(--zf-ui-scale, 1));
    cursor: default;
  }
  .cp-dialog {
    width: min(620px, 92vw);
    max-height: 70vh;
    display: flex;
    flex-direction: column;
    border-radius: 14px;
    background: rgba(24, 25, 30, 0.98);
    color: #f2f4f8;
    border: 1px solid rgba(255, 255, 255, 0.18);
    box-shadow: 0 18px 54px rgba(0, 0, 0, 0.65);
    overflow: hidden;
  }
  .high-contrast .cp-dialog {
    background: #000000;
    color: #ffffff;
    border: 2px solid #ffffff;
  }
  .cp-header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.12);
  }
  .cp-kicker {
    font-size: 0.78em;
    font-weight: 700;
    padding: 3px 7px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.1);
    color: #cbd5e1;
  }
  .cp-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font-size: 1em;
    outline: none;
  }
  .cp-input::placeholder {
    color: rgba(242, 244, 248, 0.5);
  }
  .cp-profile {
    font-size: 0.78em;
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 22%, transparent);
    border: 1px solid color-mix(in srgb, var(--zf-accent, #4285f4) 55%, transparent);
    white-space: nowrap;
  }
  .cp-close {
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(255, 255, 255, 0.08);
    color: inherit;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 0.78em;
    cursor: pointer;
  }
  .cp-list {
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .cp-empty {
    padding: 20px;
    text-align: center;
    opacity: 0.65;
  }
  .cp-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: inherit;
    text-align: left;
    font-size: 0.94em;
    cursor: pointer;
    transition: background 0.12s ease;
  }
  .reduced-motion .cp-item {
    transition: none;
  }
  .cp-item.selected {
    background: color-mix(in srgb, var(--zf-accent, #4285f4) 24%, rgba(255, 255, 255, 0.06));
    border-color: color-mix(in srgb, var(--zf-accent, #4285f4) 65%, transparent);
  }
  .high-contrast .cp-item.selected {
    background: #1d4ed8;
    border-color: #ffff00;
    color: #ffffff;
  }
  .cp-cat {
    font-size: 0.72em;
    font-weight: 700;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.1);
    min-width: 66px;
    text-align: center;
  }
  .cp-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cp-shortcut {
    font-size: 0.78em;
    padding: 2px 6px;
    border-radius: 5px;
    background: rgba(0, 0, 0, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.2);
  }
</style>
