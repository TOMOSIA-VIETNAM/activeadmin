import Icon from './components/Icon';
import { sideRow } from './components/row';
import Tip from './components/Tip';
import { chooseLocale, locale, locales } from './i18n';
import { mayLeave } from './route';

type Props = {
  /** Drawn as a line of the sidebar rather than a box. */
  inSidebar?: boolean;
  narrow?: boolean;
};

/** Hidden when the app offers only one language. */
export default function LocaleSwitcher({ inSidebar, narrow }: Props) {
  if (locales().length < 2) return null;
  const current = locales().find((l) => l.code === locale())?.name;
  const select = (className: string) => (
    <select
      aria-label="Language"
      className={className}
      value={locale()}
      onChange={(e) => mayLeave() && chooseLocale(e.target.value)}
    >
      {locales().map((l) => (
        <option key={l.code} value={l.code}>{l.name}</option>
      ))}
    </select>
  );
  if (!inSidebar) return select('rounded-md border border-slate-300 bg-white px-2 py-1 text-sm');
  return (
    <Tip text={narrow ? current : undefined} side="right" className="flex flex-col">
      {/* The browser's own list, unseen, over a row drawn like the others. */}
      <span className={`relative has-focus-visible:outline-2 has-focus-visible:outline-brand-500 ${sideRow(narrow)}`}>
        <Icon name="globe" />
        <span aria-hidden="true" className={`flex flex-1 items-center justify-between ${narrow ? 'md:hidden' : ''}`}>
          {current}
          <Icon name="chevron-down" />
        </span>
        {select('absolute inset-0 w-full cursor-pointer opacity-0')}
      </span>
    </Tip>
  );
}
