import { cspNonce } from '../../lib/csp';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { bracketMatching, defaultHighlightStyle, indentOnInput, syntaxHighlighting } from '@codemirror/language';
import { Compartment, EditorState } from '@codemirror/state';
import { drawSelection, EditorView, keymap, lineNumbers } from '@codemirror/view';
import { useEffect, useRef } from 'react';
import './code-editor.css';
import { support } from '../values/languages';

type Props = {
  id: string;
  value: string;
  onChange: (text: string) => void;
  /** What it's written in, as the server names it. */
  language?: string;
  /** Lines tall. */
  rows: number;
  label?: string;
};

/** One line's height, in rem. */
const LINE = 1.4;

/**
 * Code with colors, line numbers and indentation. Loaded only when a form
 * needs it, and drawn once: afterwards the editor holds the value and reports
 * each change.
 */
export default function CodeEditor({ id, value, onChange, language, rows, label }: Props) {
  const host = useRef<HTMLDivElement>(null);
  // The listener is added once, so it looks up the newest callback.
  const latest = useRef(onChange);
  latest.current = onChange;

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const colors = new Compartment();
    const view = new EditorView({
      parent: el,
      state: EditorState.create({
        doc: value,
        extensions: [
          lineNumbers(),
          history(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
          keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
          // The styles it adds to the page carry the page's nonce, if it has one.
          EditorView.cspNonce.of(cspNonce()),
          EditorView.contentAttributes.of({ id, 'aria-label': label ?? id, spellcheck: 'false' }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) latest.current(update.state.doc.toString());
          }),
          colors.of([]),
        ],
      }),
    });
    // The language's rules arrive as they're needed.
    let gone = false;
    support(language).then((rules) => {
      if (!gone && rules) view.dispatch({ effects: colors.reconfigure(rules) });
    });
    return () => {
      gone = true;
      view.destroy();
    };
  }, []);

  return (
    <div
      ref={host}
      className="code-editor overflow-hidden rounded-md border border-slate-300 bg-white text-sm focus-within:border-brand-500 focus-within:ring-2 focus-within:ring-brand-500/30"
      style={{ ['--code-height' as string]: `${rows * LINE + 0.75}rem` }}
    />
  );
}
