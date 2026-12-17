'use client';

import React from 'react';
import { renderMarkdown } from '../lib/markdown';

interface SafeMarkdownProps {
  content: string;
  className?: string;
  id?: string;
}

export function SafeMarkdown({ content, className, id }: SafeMarkdownProps) {
  const html = React.useMemo(() => renderMarkdown(content ?? ''), [content]);
  return <div id={id} className={className} dangerouslySetInnerHTML={{ __html: html }} />;
}
