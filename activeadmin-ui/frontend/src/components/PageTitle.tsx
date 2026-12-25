import { useEffect } from 'react';
import { appTitle } from '../lib/i18n';
import { windowTitle } from '../lib/pageTitle';

/** Puts `text` in the browser tab while the page that shows it is there; draws nothing. */
export default function PageTitle({ text }: { text?: string }) {
  useEffect(() => {
    document.title = windowTitle(text, appTitle());
    return () => {
      document.title = appTitle();
    };
  }, [text]);
  return null;
}
