import { useState } from 'react';
import { ApiError, request } from '../../api/api';
import Dialog from '../../components/Dialog';
import RecordSelect from '../../fields/widgets/RecordSelect';
import { t } from '../../lib/i18n';

type Props = {
  url: string;
  resource: string;
  onDone: () => void;
  onClose: () => void;
  onError: (error: unknown) => void;
};

export default function AttachDialog({ url, resource, onDone, onClose, onError }: Props) {
  const [record, setRecord] = useState('');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const failed = (error: unknown) => {
    if (error instanceof ApiError) setError(error.message);
    else onError(error);
  };
  const attach = () => {
    if (!record || saving) return;
    setSaving(true);
    setError('');
    request(`${url}/members/${encodeURIComponent(record)}`, 'PUT')
      .then(onDone, failed)
      .finally(() => setSaving(false));
  };
  return (
    <Dialog title={t('related_panel.attach_title', { resource })} submit={t('related_panel.attach')}
      submitDisabled={!record || saving} preventCancel={saving}
      onSubmit={attach} onCancel={() => { if (!saving) onClose(); }}>
      <p>{t('related_panel.attach_help')}</p>
      <RecordSelect id="attach-record" label={t('related_panel.find_record')}
        url={`${url}/options`} value={record} onChange={setRecord} none={t('form.choose')}
        className="input" alwaysSearch onError={failed} />
      {error && <p role="alert" className="text-sm text-red-700">{error}</p>}
    </Dialog>
  );
}
