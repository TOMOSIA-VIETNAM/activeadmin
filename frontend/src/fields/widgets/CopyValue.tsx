import { type ReactNode, useEffect, useRef, useState } from 'react';
import Icon from '../../components/Icon';
import { t } from '../../lib/i18n';

type Result = 'copied' | 'failed';

export async function copyText(text: string) {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }
  // The async clipboard is unavailable on some HTTP deployments.
  const input = document.createElement('textarea');
  input.value = text;
  input.readOnly = true;
  input.style.cssText = 'position:fixed;left:-10000px;top:0';
  const previous = document.activeElement;
  const selection = document.getSelection();
  const ranges = Array.from({ length: selection?.rangeCount ?? 0 }, (_, i) => selection!.getRangeAt(i));
  document.body.append(input);
  try {
    input.select();
    if (!document.execCommand('copy')) throw new Error('Clipboard write failed');
  } finally {
    input.remove();
    if (previous instanceof HTMLElement) previous.focus({ preventScroll: true });
    if (selection) {
      selection.removeAllRanges();
      for (const range of ranges) selection.addRange(range);
    }
  }
}

export default function CopyValue({ label, truncate, fallback, children }: {
  label: string;
  truncate: boolean;
  /** What to copy when what is shown has no text, as a picture has not. */
  fallback?: string;
  children: ReactNode;
}) {
  const value = useRef<HTMLSpanElement>(null);
  const [result, setResult] = useState<Result>();

  useEffect(() => {
    if (!result) return;
    const timeout = setTimeout(() => setResult(undefined), 2000);
    return () => clearTimeout(timeout);
  }, [result]);

  const copy = async () => {
    const text = value.current?.textContent || fallback;
    if (!text) return;
    try {
      await copyText(text);
      setResult('copied');
    } catch {
      setResult('failed');
    }
  };
  const action = t('clipboard.copy', { field: label });
  const status = result ? t(`clipboard.${result}`) : '';
  const visible = result ? 'opacity-100' : '[@media(hover:hover)]:opacity-0 group-hover/copy:opacity-100 group-focus-within/copy:opacity-100';

  return (
    <span className="group/copy inline-flex max-w-full items-start gap-1 align-middle">
      <span ref={value} className={`min-w-0 ${truncate ? 'truncate' : 'wrap-anywhere'}`}>{children}</span>
      <button
        type="button"
        className={`inline-flex shrink-0 cursor-pointer rounded p-0.5 ${result === 'failed' ? 'text-red-700' : 'text-slate-500 hover:text-brand-600'} ${visible}`}
        aria-label={action}
        title={status || action}
        onClick={copy}
      >
        <Icon name={result === 'copied' ? 'check' : result === 'failed' ? 'close' : 'copy'} />
      </button>
      <span role="status" className="sr-only">{status}</span>
    </span>
  );
}
