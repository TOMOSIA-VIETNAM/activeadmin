import { chooseScheme, panelAppearance, useScheme, type Scheme } from '../lib/appearance';
import { t } from '../lib/i18n';
import Tip from './Tip';

/** Each press moves to the next; the keyboard shortcut goes the same way. */
const NEXT: Record<Scheme, Scheme> = { light: 'dark', dark: 'auto', auto: 'light' };

const DRAWINGS: Record<Scheme, string> = {
  light: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4',
  dark: 'M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5Z',
  auto: 'M3 5h18v11H3ZM8 20h8M12 16v4',
};

/** One button, drawn as the scheme in use: a sun, a moon, or a screen for the system's. */
export default function ThemeSwitcher() {
  const scheme = useScheme();
  if (panelAppearance().locked) return null;
  const name = `${t('theme.label')}: ${t(`theme.${scheme}`)}`;
  return (
    <Tip text={name}>
      <button
        type="button"
        data-hotkey="theme"
        className="btn-icon"
        aria-label={name}
        onClick={() => chooseScheme(NEXT[scheme])}
      >
        <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className="size-4">
          <path d={DRAWINGS[scheme]} />
        </svg>
      </button>
    </Tip>
  );
}
