import { type RefObject, useEffect, useState } from 'react';
import Icon from '../components/Icon';
import { t } from '../lib/i18n';

export default function BackToTop({ threshold, target }: { threshold: number; target: RefObject<HTMLElement | null> }) {
  const [visible, setVisible] = useState(() => window.scrollY >= threshold);

  useEffect(() => {
    const update = () => setVisible(window.scrollY >= threshold);
    window.addEventListener('scroll', update, { passive: true });
    update();
    return () => window.removeEventListener('scroll', update);
  }, [threshold]);

  if (!visible) return null;
  return (
    <button type="button" className="btn fixed left-1/2 top-3 z-30 -translate-x-1/2 shadow-sm print:hidden"
      onClick={() => {
        target.current?.focus({ preventScroll: true });
        const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        window.scrollTo({ top: 0, behavior: reduce ? 'auto' : 'smooth' });
      }}>
      <Icon name="arrow-up" />
      {t('app.back_to_top')}
    </button>
  );
}
