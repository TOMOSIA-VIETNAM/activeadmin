import { chooseScheme, panelAppearance, useScheme, type Scheme } from '../lib/appearance';
import { t } from '../lib/i18n';

const schemes = ['light', 'dark', 'auto'] as const;

export default function ThemeSwitcher() {
  const scheme = useScheme();
  if (panelAppearance().locked) return null;
  const label = t('theme.label');
  return (
    <label className="flex items-center gap-2 text-sm">
      {label}
      <select
        data-hotkey="theme"
        className="input min-w-0"
        value={scheme}
        onChange={(event) => chooseScheme(event.target.value as Scheme)}
      >
        {schemes.map((choice) => <option key={choice} value={choice}>{t(`theme.${choice}`)}</option>)}
      </select>
    </label>
  );
}
