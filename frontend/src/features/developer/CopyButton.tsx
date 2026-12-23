import { useEffect, useState } from 'react';
import Icon from '../../components/Icon';
import { copyText } from '../../fields/widgets/CopyValue';
import { t } from '../../lib/i18n';

/** A button that copies `text` and says whether it did. `about` tells buttons of one page apart. */
export default function CopyButton({ text, label, about }: { text: string; label: string; about?: string }) {
  const [result, setResult] = useState<'copied' | 'failed'>();
  useEffect(() => {
    if (!result) return;
    const timeout = setTimeout(() => setResult(undefined), 2000);
    return () => clearTimeout(timeout);
  }, [result]);
  return (
    <>
      <button
        type="button"
        className="btn shrink-0"
        aria-label={about ? `${label}: ${about}` : undefined}
        onClick={() => copyText(text).then(() => setResult('copied'), () => setResult('failed'))}
      >
        <Icon name={result === 'copied' ? 'check' : 'copy'} />{label}
      </button>
      <span role="status" className={result === 'failed' ? 'text-sm text-red-700' : 'sr-only'}>
        {result ? t(`clipboard.${result}`) : ''}
      </span>
    </>
  );
}
