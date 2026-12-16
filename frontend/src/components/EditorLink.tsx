import { t } from '../lib/i18n';

export default function EditorLink({ url }: { url?: string | null }) {
  if (!url) return null;
  return <a href={url} className="btn">{t('actions.open_in_editor')}</a>;
}
