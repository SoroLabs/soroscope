'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const { renderMarkdown, isSafeUrl } = require('../markdown');

test('markdown: renders headings, emphasis, code and lists', () => {
  const html = renderMarkdown(
    '# Title\n\nSome **bold** and *italic* and `code`.\n\n- one\n- two\n\n1. first\n2. second',
  );
  assert.match(html, /<h1>Title<\/h1>/);
  assert.match(html, /<strong>bold<\/strong>/);
  assert.match(html, /<em>italic<\/em>/);
  assert.match(html, /<code>code<\/code>/);
  assert.match(html, /<ul><li>one<\/li><li>two<\/li><\/ul>/);
  assert.match(html, /<ol><li>first<\/li><li>second<\/li><\/ol>/);
});

test('markdown: renders fenced code blocks without interpreting inner markup', () => {
  const html = renderMarkdown('```rust\nlet x = **not bold**;\n```');
  assert.equal(
    html,
    '<pre><code class="language-rust">let x = **not bold**;</code></pre>',
  );
});

test('markdown: allows safe http, https, mailto and relative links', () => {
  for (const url of ['https://example.com/a', 'http://example.com', 'mailto:a@b.co', '/docs', '#top', './x.md']) {
    assert.equal(isSafeUrl(url), true, url);
  }
  const html = renderMarkdown('[docs](https://example.com/docs)');
  assert.match(html, /<a href="https:\/\/example\.com\/docs" target="_blank" rel="noopener noreferrer nofollow">docs<\/a>/);
});

test('markdown: blocks dangerous URL schemes in links', () => {
  const payloads = [
    '[x](javascript:alert(1))',
    '[x](JAVASCRIPT:alert(1))',
    '[x]( javascript:alert(1))',
    '[x](data:text/html,<script>alert(1)</script>)',
    '[x](vbscript:msgbox(1))',
    '[x](file:///etc/passwd)',
    '[x](//evil.example)',
    '[x](java\nscript:alert(1))',
  ];
  for (const payload of payloads) {
    assert.equal(isSafeUrl(payload.match(/\]\(([^)]+)\)/)[1]), false, payload);
    const html = renderMarkdown(payload);
    assert.doesNotMatch(html, /<a /, payload);
    assert.doesNotMatch(html, /href=/i, payload);
  }
});

test('markdown: escapes raw HTML and script XSS payloads', () => {
  const fixtures = [
    '<script>alert(1)</script>',
    '<img src=x onerror=alert(1)>',
    '<svg onload=alert(1)>',
    '<a href="javascript:alert(1)">x</a>',
    '"><script>alert(1)</script>',
    '<iframe src="https://evil.example"></iframe>',
  ];
  for (const fixture of fixtures) {
    const html = renderMarkdown(fixture);
    assert.doesNotMatch(html, /<script/i, fixture);
    assert.doesNotMatch(html, /<img/i, fixture);
    assert.doesNotMatch(html, /<svg/i, fixture);
    assert.doesNotMatch(html, /<iframe/i, fixture);
    assert.doesNotMatch(html, /onerror=/i, fixture);
    assert.doesNotMatch(html, /onload=/i, fixture);
  }
});

test('markdown: escapes HTML inside inline code and code fences', () => {
  const inline = renderMarkdown('`<script>alert(1)</script>`');
  assert.equal(inline, '<p><code>&lt;script&gt;alert(1)&lt;/script&gt;</code></p>');
  const fenced = renderMarkdown('```\n<script>alert(1)</script>\n```');
  assert.match(fenced, /&lt;script&gt;alert\(1\)&lt;\/script&gt;/);
  assert.doesNotMatch(fenced, /<script/i);
});

test('markdown: escapes quotes in attributes and text', () => {
  const html = renderMarkdown('A "quote" & \'apostrophe\'');
  assert.match(html, /&quot;quote&quot;/);
  assert.match(html, /&amp;/);
  assert.match(html, /&#39;apostrophe&#39;/);
});

test('markdown: empty input returns empty string', () => {
  assert.equal(renderMarkdown(''), '');
  assert.equal(renderMarkdown(null), '');
  assert.equal(renderMarkdown(undefined), '');
});
