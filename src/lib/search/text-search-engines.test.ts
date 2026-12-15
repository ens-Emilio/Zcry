import { describe, expect, it } from "vitest";
import { buildAdvancedSearchUrl } from "./text-search-engines.ts";

describe("text-search-engines", () => {
  it("builds URLs using explicit custom templates", () => {
    expect(
      buildAdvancedSearchUrl("google", "rust async", {
        customTemplate: "https://search.example.com/?q={query}&lang=en",
      })
    ).toBe("https://search.example.com/?q=rust%20async&lang=en");

    expect(
      buildAdvancedSearchUrl("google", "svelte 5", {
        customTemplate: "https://kagi.com/search?q=%s",
      })
    ).toBe("https://kagi.com/search?q=svelte%205");

    expect(
      buildAdvancedSearchUrl("custom-1", "tauri ipc", {
        customEngines: [
          {
            id: "custom-1",
            name: "Custom",
            urlTemplate: "https://custom.local/find?term={query}",
          },
        ],
      })
    ).toBe("https://custom.local/find?term=tauri%20ipc");
  });

  it("applies sanitized site: domain filters", () => {
    expect(
      buildAdvancedSearchUrl("duckduckgo", "ownership", {
        domainFilter: "https://doc.rust-lang.org/book/",
      })
    ).toBe("https://duckduckgo.com/?q=ownership%20site%3Adoc.rust-lang.org");

    expect(
      buildAdvancedSearchUrl("google", "release notes", {
        domainFilter: "site: github.com/tauri-apps",
      })
    ).toBe("https://www.google.com/search?q=release%20notes%20site%3Agithub.com");

    expect(
      buildAdvancedSearchUrl("google", "", {
        domainFilter: "example.com",
      })
    ).toBe("https://www.google.com/search?q=site%3Aexample.com");
  });

  it("wraps exact phrases without double-quoting and combines with domain filter", () => {
    expect(
      buildAdvancedSearchUrl("google", "zero flow", {
        exactPhrase: true,
      })
    ).toBe("https://www.google.com/search?q=%22zero%20flow%22");

    expect(
      buildAdvancedSearchUrl("google", '"already quoted"', {
        exactPhrase: true,
        domainFilter: "zeroflow.app",
      })
    ).toBe("https://www.google.com/search?q=%22already%20quoted%22%20site%3Azeroflow.app");
  });
});
