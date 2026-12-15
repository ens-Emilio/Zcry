// Text search engines. Port of reference/CTS/Search/GoogleSearchUrl.cs + TextSearchUrlBuilder.cs.
// All are pure URL builders — no platform coupling.

export interface TextSearchEngine {
  id: string;
  name: string;
  buildUrl(query: string): string;
}

function encoded(query: string): string {
  return encodeURIComponent(query);
}

export const textSearchEngines: TextSearchEngine[] = [
  {
    id: "google",
    name: "Google",
    buildUrl: (q) => `https://www.google.com/search?q=${encoded(q)}`,
  },
  {
    id: "bing",
    name: "Bing",
    buildUrl: (q) => `https://www.bing.com/search?q=${encoded(q)}`,
  },
  {
    id: "duckduckgo",
    name: "DuckDuckGo",
    buildUrl: (q) => `https://duckduckgo.com/?q=${encoded(q)}`,
  },
  {
    id: "kagi",
    name: "Kagi",
    buildUrl: (q) => `https://kagi.com/search?q=${encoded(q)}`,
  },
  {
    id: "qwant",
    name: "Qwant",
    buildUrl: (q) => `https://www.qwant.com/?q=${encoded(q)}`,
  },
  {
    id: "startpage",
    name: "Startpage",
    buildUrl: (q) => `https://www.startpage.com/sp/search?query=${encoded(q)}`,
  },
];

// "Match image search": plain Google query, matching CircleFlow's default behavior
// where the text search engine mirrors the visual provider when applicable.
export const matchImageSearchEngine: TextSearchEngine = {
  id: "matchimagesearch",
  name: "Match image search",
  buildUrl: (q) => `https://www.google.com/search?q=${encoded(q)}`,
};

export function engineById(id: string): TextSearchEngine {
  return textSearchEngines.find((e) => e.id === id) ?? matchImageSearchEngine;
}

export interface CustomSearchEngine {
  id: string;
  name: string;
  urlTemplate: string;
}

export interface AdvancedSearchOptions {
  customTemplate?: string;
  domainFilter?: string;
  exactPhrase?: boolean;
  customEngines?: readonly CustomSearchEngine[];
}

export function sanitizeDomainFilter(domain?: string): string {
  if (!domain) return "";
  return domain
    .trim()
    .replace(/^site:/i, "")
    .replace(/^https?:\/\//i, "")
    .split("/")[0]
    ?.replace(/\s+/g, "")
    .trim() ?? "";
}

export function applySearchTemplate(template: string, query: string): string {
  const trimmed = template.trim();
  const enc = encoded(query);
  if (trimmed.includes("{query}")) {
    return trimmed.replaceAll("{query}", enc);
  }
  if (trimmed.includes("%s")) {
    return trimmed.replaceAll("%s", enc);
  }
  return `${trimmed}${enc}`;
}

export function buildAdvancedSearchUrl(
  engineId: string,
  query: string,
  opts: AdvancedSearchOptions = {}
): string {
  let effectiveQuery = query.trim();
  if (
    opts.exactPhrase &&
    effectiveQuery.length > 0 &&
    !(effectiveQuery.startsWith('"') && effectiveQuery.endsWith('"'))
  ) {
    effectiveQuery = `"${effectiveQuery}"`;
  }

  const domain = sanitizeDomainFilter(opts.domainFilter);
  if (domain) {
    effectiveQuery = effectiveQuery ? `${effectiveQuery} site:${domain}` : `site:${domain}`;
  }

  const explicitTemplate = opts.customTemplate?.trim();
  if (explicitTemplate) {
    return applySearchTemplate(explicitTemplate, effectiveQuery);
  }

  const matchedCustom = opts.customEngines?.find((e) => e.id === engineId);
  if (matchedCustom && matchedCustom.urlTemplate.trim()) {
    return applySearchTemplate(matchedCustom.urlTemplate, effectiveQuery);
  }

  return engineById(engineId).buildUrl(effectiveQuery);
}
