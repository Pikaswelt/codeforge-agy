import { Check, Copy } from 'lucide-react';
import { useState, type ReactNode } from 'react';

function CodeBlock({ lang, code }: { lang: string; code: string }) {
  const [copied, setCopied] = useState(false);

  const copy = () => {
    void navigator.clipboard.writeText(code);
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  };

  return (
    <div className="my-2 overflow-hidden rounded-lg border border-white/[0.08] bg-[#07090d]">
      <div className="flex items-center justify-between border-b border-white/[0.06] bg-white/[0.02] px-3 py-1 text-[11px] text-slate-400">
        <span className="font-mono">{lang || 'text'}</span>
        <button
          type="button"
          onClick={copy}
          className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] text-slate-400 hover:bg-white/[0.06] hover:text-slate-200"
        >
          {copied ? <Check className="h-3 w-3 text-emerald-400" /> : <Copy className="h-3 w-3" />}
          {copied ? 'Kopiert' : 'Kopieren'}
        </button>
      </div>
      <pre className="overflow-x-auto p-3 font-mono text-[12px] leading-relaxed text-slate-200">
        <code>{code}</code>
      </pre>
    </div>
  );
}

function renderInline(text: string): ReactNode[] {
  const parts: ReactNode[] = [];
  const regex = /(`[^`]+`|\*\*[^*]+\*\*|\[[^\]]+\]\([^)]+\))/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      parts.push(text.slice(lastIndex, match.index));
    }
    const token = match[0];
    if (token.startsWith('`') && token.endsWith('`')) {
      parts.push(
        <code
          key={key++}
          className="rounded bg-white/[0.08] px-1.5 py-0.5 font-mono text-[12px] text-orange-200"
        >
          {token.slice(1, -1)}
        </code>,
      );
    } else if (token.startsWith('**') && token.endsWith('**')) {
      parts.push(
        <strong key={key++} className="font-semibold text-white">
          {token.slice(2, -2)}
        </strong>,
      );
    } else if (token.startsWith('[')) {
      const m = token.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
      if (m) {
        parts.push(
          <span key={key++} className="text-sky-400 underline decoration-sky-400/40" title={m[2]}>
            {m[1]}
          </span>,
        );
      } else {
        parts.push(token);
      }
    }
    lastIndex = regex.lastIndex;
  }
  if (lastIndex < text.length) {
    parts.push(text.slice(lastIndex));
  }
  return parts;
}

export function MarkdownView({ content }: { content: string }) {
  if (!content) return null;

  const blocks: Array<{ kind: 'code'; lang: string; text: string } | { kind: 'text'; text: string }> =
    [];
  const fenceRegex = /```([a-zA-Z0-9_-]*)\n([\s\S]*?)```/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = fenceRegex.exec(content)) !== null) {
    if (m.index > last) {
      blocks.push({ kind: 'text', text: content.slice(last, m.index) });
    }
    blocks.push({ kind: 'code', lang: m[1], text: m[2].replace(/\n$/, '') });
    last = fenceRegex.lastIndex;
  }
  if (last < content.length) {
    blocks.push({ kind: 'text', text: content.slice(last) });
  }

  return (
    <div className="space-y-2 text-[13px] leading-relaxed text-slate-200">
      {blocks.map((blk, i) => {
        if (blk.kind === 'code') {
          return <CodeBlock key={i} lang={blk.lang} code={blk.text} />;
        }
        return (
          <div key={i} className="space-y-1.5">
            {blk.text.split('\n').map((line, li) => {
              const trimmed = line.trim();
              if (!trimmed) return <div key={li} className="h-1" />;
              if (trimmed.startsWith('### ')) {
                return (
                  <h4 key={li} className="pt-1 text-xs font-semibold text-white">
                    {renderInline(trimmed.slice(4))}
                  </h4>
                );
              }
              if (trimmed.startsWith('## ')) {
                return (
                  <h3 key={li} className="pt-1 text-sm font-semibold text-white">
                    {renderInline(trimmed.slice(3))}
                  </h3>
                );
              }
              if (trimmed.startsWith('- ') || trimmed.startsWith('* ')) {
                return (
                  <div key={li} className="flex gap-2 pl-1">
                    <span className="text-slate-500">•</span>
                    <div className="min-w-0 flex-1">{renderInline(trimmed.slice(2))}</div>
                  </div>
                );
              }
              return (
                <p key={li} className="whitespace-pre-wrap break-words">
                  {renderInline(line)}
                </p>
              );
            })}
          </div>
        );
      })}
    </div>
  );
}
