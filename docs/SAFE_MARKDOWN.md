# Safe Markdown Rendering

Issue #1599 adds a dependency-free safe markdown renderer for diagnostic and
documentation content that may come from backend or external sources.

## Implementation

- `web/lib/markdown.js` (+ `markdown.d.ts`) exposes `renderMarkdown(source)`,
  `escapeHtml(value)` and `isSafeUrl(url)`.
- `web/components/SafeMarkdown.tsx` renders the generated HTML output through
  `dangerouslySetInnerHTML`. All source text is HTML-escaped before any markdown
  conversion, so raw HTML is never emitted.
- `web/components/GasGolfingSuggestionsTable.tsx` renders suggestion
  descriptions (table rows and preview panel) with `SafeMarkdown`.

## Allowed markdown features

- Headings: `#` through `######`
- Paragraphs with soft line breaks (`<p>` and `<br />`)
- Unordered lists (`-`, `*`, `+`) and ordered lists (`1.`, `2)`)
- Inline formatting: `**bold**`, `*italic*`, `` `inline code` ``
- Fenced code blocks with optional language (` ```ts ... ``` `)
- Links: `[label](url)`

## Security rules

- Raw HTML (including `<script>`, `<img>`, `<svg>`, `<iframe>`, event handler
  attributes) is escaped and rendered as visible text.
- Links are only converted to `<a>` when the URL uses `http:`, `https:`,
  `mailto:` or a relative path. `javascript:`, `data:`, `vbscript:`, `file:`,
  `blob:` and protocol-relative `//` URLs are rejected and rendered as plain
  label text. Scheme checks are case-insensitive and ignore whitespace/control
  characters.
- Generated links open with `target="_blank"` and `rel="noopener noreferrer nofollow"`.
- No images, HTML entities passthrough, or embedded HTML are supported.

## Tests

`web/lib/__tests__/markdown.test.js` covers formatting fixtures and XSS
payloads (`<script>`, `<img onerror>`, `<svg onload>`, `<iframe>`,
`javascript:`, `data:`, `vbscript:`, `file:`, protocol-relative URLs).
