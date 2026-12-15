import { describe, expect, it } from "vitest";
import {
  dictionaries,
  formatBytes,
  formatDimensions,
  t,
  tp,
  type TranslationKey,
} from "./i18n.ts";

function placeholders(text: string): string[] {
  return [...text.matchAll(/\{([a-zA-Z0-9_]+)\}/g)]
    .map((m) => m[1]!)
    .sort();
}

describe("i18n", () => {
  it("keeps full key and placeholder parity between en and pt-BR", () => {
    const enKeys = Object.keys(dictionaries.en).sort();
    const ptKeys = Object.keys(dictionaries["pt-BR"]).sort();

    expect(ptKeys).toEqual(enKeys);

    for (const key of enKeys as TranslationKey[]) {
      const enVal = dictionaries.en[key];
      const ptVal = dictionaries["pt-BR"][key];
      expect(enVal.trim().length, `empty en value for ${key}`).toBeGreaterThan(0);
      expect(ptVal.trim().length, `empty pt-BR value for ${key}`).toBeGreaterThan(0);
      expect(placeholders(ptVal), `placeholder mismatch for ${key}`).toEqual(
        placeholders(enVal)
      );
    }
  });

  it("interpolates parameters and preserves missing placeholders", () => {
    expect(
      t("ocr.batchProgress", { done: 3, total: 10 }, "en")
    ).toBe("Processing 3 of 10 files");
    expect(
      t("ocr.batchProgress", { done: 3, total: 10 }, "pt-BR")
    ).toBe("Processando 3 de 10 arquivos");
    expect(t("ocr.missingPackageHint", { pkg: "tesseract-ocr-por" }, "en")).toBe(
      "Install package tesseract-ocr-por to enable {language}."
    );
    expect(t("nonexistent.key", undefined, "en")).toBe("nonexistent.key");
  });

  it("handles pluralization rules with zero, singular, and plural keys", () => {
    expect(
      tp("library.itemCountOne", "library.itemCountMany", 0, undefined, "library.itemCountZero", "en")
    ).toBe("No captures");
    expect(
      tp("library.itemCountOne", "library.itemCountMany", 1, undefined, "library.itemCountZero", "en")
    ).toBe("1 capture");
    expect(
      tp("library.itemCountOne", "library.itemCountMany", 5, undefined, "library.itemCountZero", "en")
    ).toBe("5 captures");

    expect(
      tp("ocr.wordCountOne", "ocr.wordCountMany", 1, undefined, undefined, "pt-BR")
    ).toBe("1 palavra reconhecida");
    expect(
      tp("ocr.wordCountOne", "ocr.wordCountMany", 4, undefined, undefined, "pt-BR")
    ).toBe("4 palavras reconhecidas");
  });

  it("formats byte sizes across units", () => {
    expect(formatBytes(0, "en")).toBe("0 B");
    expect(formatBytes(-50, "en")).toBe("0 B");
    expect(formatBytes(Number.NaN, "en")).toBe("0 B");
    expect(formatBytes(512, "en")).toBe("512 B");
    expect(formatBytes(1536, "en")).toBe("1.5 KB");
    expect(formatBytes(1536, "pt-BR")).toBe("1,5 KB");
    expect(formatBytes(15 * 1024 * 1024, "en")).toBe("15 MB");
    expect(formatBytes(2 * 1024 * 1024 * 1024, "en")).toBe("2 GB");
  });

  it("formats pixel dimensions with rounding and locale separators", () => {
    expect(formatDimensions(1920.4, 1080.6, "en")).toBe("1,920 x 1,081 px");
    expect(formatDimensions(1920.4, 1080.6, "pt-BR")).toBe("1.920 x 1.081 px");
  });
});
