import { useState } from 'react';
import { panelAppearance, useDark } from '../lib/appearance';

/** The panel logo, with the title's initial as a fallback. */
export default function Mark({ title }: { title: string }) {
  const dark = useDark();
  const { logo, logo_dark, logo_mobile } = panelAppearance();
  const src = (dark ? logo_dark ?? logo : logo) ?? logo_mobile;
  const [failed, setFailed] = useState<string>();
  if (src && failed !== src) {
    return (
      <picture className="shrink-0" aria-hidden="true">
        {logo_mobile && failed !== logo_mobile && <source media="(max-width: 767px)" srcSet={logo_mobile} />}
        <img src={src} alt="" className="max-h-9 w-auto max-w-32 object-contain"
          onError={(event) => setFailed(event.currentTarget.currentSrc === event.currentTarget.src ? src : logo_mobile ?? src)} />
      </picture>
    );
  }
  return (
    <span aria-hidden="true" className="grid size-7 shrink-0 place-items-center rounded-md bg-brand-button text-sm font-bold text-on-dark">
      {[...title][0]?.toUpperCase()}
    </span>
  );
}
