import { chooseLocale, locale, locales, t } from '../lib/i18n';
import { PATHS } from '../lib/icons';
import { mayLeave } from './route';

/** Hidden when the app offers only one language. */
export default function LocaleSwitcher() {
  if (locales().length < 2) return null;
  return (
    <span className="relative inline-flex items-center rounded-md text-slate-500 hover:bg-slate-100 hover:text-slate-900">
      <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className="pointer-events-none absolute start-2 size-4">
        <path d={PATHS.globe} />
      </svg>
      <select
        aria-label={t('app.language')}
        className="h-7 cursor-pointer appearance-none rounded-md bg-transparent ps-8 pe-2 text-sm text-slate-700 pointer-coarse:h-10"
        value={locale()}
        onChange={(e) => mayLeave() && chooseLocale(e.target.value)}
      >
        {locales().map((l) => (
          <option key={l.code} value={l.code}>{l.name}</option>
        ))}
      </select>
    </span>
  );
}
