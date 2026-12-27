'use strict';

/**
 * Minimal, dependency-free markdown renderer for untrusted diagnostic/doc
 * content (#1599). All HTML is escaped first; only a safe subset of markdown
 * is converted to markup and links are restricted to http(s), mailto and
 * same-origin relative URLs.
 */
function escapeHtml(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function isSafeUrl(raw) {
  const url = String(raw ?? '').trim();
  if (!url) return false;
  if (url.startsWith('//')) return false;
  const compact = url.replace(/[\u0000-\u0020]+/g, '').toLowerCase();
  if (/^(javascript|data|vbscript|file|blob):/.test(compact)) return false;
  if (/^[a-z][a-z0-9+.-]*:/.test(compact)) {
    return /^(https?|mailto):/.test(compact);
  }
  return true;
}

function renderInline(raw) {
  const parts = String(raw ?? '').split(/(`[^`]*`)/g);
  return parts
    .map((part) => {
      if (part.length >= 2 && part.startsWith('`') && part.endsWith('`')) {
        return `<code>${escapeHtml(part.slice(1, -1))}</code>`;
      }
      let out = escapeHtml(part);
      out = out.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (match, label, url) => {
        const originalUrl = url.replace(/&amp;/g, '&');
        if (!isSafeUrl(originalUrl)) return label;
        return `<a href="${url}" target="_blank" rel="noopener noreferrer nofollow">${label}</a>`;
      });
      out = out.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
      out = out.replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>');
      return out;
    })
    .join('');
}

function renderMarkdown(source) {
  const text = String(source ?? '').replace(/\r\n?/g, '\n');
  const codeBlocks = [];
  const withPlaceholders = text.replace(
    /```([\w-]*)\n([\s\S]*?)```/g,
    (match, lang, code) => {
      const index = codeBlocks.length;
      const cls = /^[\w-]+$/.test(lang) ? ` class="language-${lang.toLowerCase()}"` : '';
      codeBlocks.push(`<pre><code${cls}>${escapeHtml(code.replace(/\n$/, ''))}</code></pre>`);
      return `\n\u0000CODE${index}\u0000\n`;
    },
  );

  const html = [];
  let listType = null;
  let paragraph = [];

  const flushParagraph = () => {
    if (paragraph.length) {
      html.push(`<p>${paragraph.map(renderInline).join('<br />')}</p>`);
      paragraph = [];
    }
  };
  const closeList = () => {
    if (listType) {
      html.push(`</${listType}>`);
      listType = null;
    }
  };

  for (const line of withPlaceholders.split('\n')) {
    const placeholder = line.match(/^\u0000CODE(\d+)\u0000$/);
    if (placeholder) {
      flushParagraph();
      closeList();
      html.push(codeBlocks[Number(placeholder[1])]);
      continue;
    }
    if (!line.trim()) {
      flushParagraph();
      closeList();
      continue;
    }
    const heading = line.match(/^(#{1,6})\s+(.*)$/);
    if (heading) {
      flushParagraph();
      closeList();
      const level = heading[1].length;
      html.push(`<h${level}>${renderInline(heading[2].trim())}</h${level}>`);
      continue;
    }
    const unordered = line.match(/^\s*[-*+]\s+(.*)$/);
    const ordered = line.match(/^\s*\d+[.)]\s+(.*)$/);
    if (unordered || ordered) {
      flushParagraph();
      const type = unordered ? 'ul' : 'ol';
      if (listType !== type) {
        closeList();
        html.push(`<${type}>`);
        listType = type;
      }
      html.push(`<li>${renderInline((unordered || ordered)[1])}</li>`);
      continue;
    }
    closeList();
    paragraph.push(line);
  }

  flushParagraph();
  closeList();
  return html.join('');
}

module.exports = { renderMarkdown, escapeHtml, isSafeUrl };
