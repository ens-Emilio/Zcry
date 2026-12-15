import { describe, expect, it } from "vitest";
import {
  buildDefaultCommandRegistry,
  DEFAULT_RECIPES,
  filterCommands,
  recipesForProfile,
  validateRecipe,
  type CaptureRecipe,
} from "./recipes.ts";

describe("recipes and command palette", () => {
  it("validates recipe fields and steps", () => {
    expect(validateRecipe(DEFAULT_RECIPES[0]!)).toEqual([]);

    const invalid: CaptureRecipe = {
      id: "  ",
      name: "",
      steps: [],
      shortcut: "",
      profileId: "default",
    };
    expect(validateRecipe(invalid)).toEqual([
      "Recipe id is required",
      "Recipe name is required",
      "Recipe must contain at least one step",
    ]);
  });

  it("filters recipes by profile, omits disabled ones, and prioritizes exact matches", () => {
    const custom: CaptureRecipe[] = [
      {
        id: "shared-default",
        name: "Default",
        steps: ["capture_region", "ocr"],
        shortcut: "",
        profileId: "default",
        enabled: true,
      },
      {
        id: "work-only",
        name: "Work",
        steps: ["capture_region", "apply_pii_masks"],
        shortcut: "",
        profileId: "work",
        enabled: true,
      },
      {
        id: "work-disabled",
        name: "Work Disabled",
        steps: ["capture_region"],
        shortcut: "",
        profileId: "work",
        enabled: false,
      },
      {
        id: "study-legacy",
        name: "Study Legacy",
        steps: ["capture_region", "export_markdown"],
        shortcut: "",
        profileId: "",
        profile: "study",
      },
    ];

    const workRecipes = recipesForProfile(custom, "work");
    expect(workRecipes.map((r) => r.id)).toEqual(["work-only", "shared-default"]);

    const studyRecipes = recipesForProfile(custom, "study");
    expect(studyRecipes.map((r) => r.id)).toEqual(["study-legacy", "shared-default"]);
  });

  it("filters and ranks commands by context, label, id/category, and keywords", () => {
    const registry = buildDefaultCommandRegistry();

    const overlayNoImage = filterCommands(registry, "", {
      windowKind: "overlay",
      hasImage: false,
      hasSelection: false,
      hasOcrText: false,
      profileId: "default",
    });
    expect(overlayNoImage.some((c) => c.id === "capture.region")).toBe(true);
    expect(overlayNoImage.some((c) => c.id === "edit.copyImage")).toBe(false);
    expect(overlayNoImage.some((c) => c.id === "recipe.recipe-redact-copy")).toBe(false);

    const searchMatches = filterCommands(
      registry,
      "webp",
      { windowKind: "overlay", hasImage: true },
    );
    expect(searchMatches.map((c) => c.id)).toContain("edit.saveImage");

    const localizedMatches = filterCommands(
      registry,
      "salvar",
      { windowKind: "overlay", hasImage: true },
      (key, fallback) => (key === "cmd.saveImage" ? "Salvar imagem" : fallback)
    );
    expect(localizedMatches[0]?.id).toBe("edit.saveImage");
  });
});
