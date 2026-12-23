import Icon from '../../components/Icon';
import useConfirm from '../../components/useConfirm';
import { useState } from 'react';
import { endpoint, type Id, request, type Resource, type Row, shortId, titleOf } from '../../api/api';
import { t } from '../../lib/i18n';
import { holdDelete } from './holdDelete';
import { deleteImpact } from './deleteImpact';

type Props = {
  resource: Resource;
  /** The records to delete. */
  ids: Id[];
  /** The record itself, when there is only one. */
  row?: Row;
  /** Called after deleting, with what to say about it. */
  onDone: (message: string) => void;
  onError: (e: unknown) => void;
};

export type Result = { deleted: number; failed: { id: Id; message: string }[] };

/** Delete every selected record, or move it to the trash. */
export default function BulkDelete({ resource, ids, row, onDone, onError }: Props) {
  const [running, setRunning] = useState(false);

  const { dialog, ask } = useConfirm();

  const run = () => {
    // The message goes where Undo is, until the time to undo is up.
    if (resource.undo_seconds) {
      holdDelete(resource, ids, t('bulk.deleted', { count: ids.length }), onError);
      return onDone('');
    }
    setRunning(true);
    request<Result>(`${endpoint(resource)}/bulk-delete`, 'POST', { ids })
      .then(({ deleted, failed }) => {
        const reasons = failed.map((f) => `#${shortId(f.id)}: ${f.message}`).join('; ');
        const said = t('bulk.deleted', { count: deleted });
        onDone(failed.length ? `${said} ${t('bulk.not_deleted', { count: failed.length, reasons })}` : said);
      })
      .catch(onError)
      .finally(() => setRunning(false));
  };

  const confirm = () => {
    const one = ids.length === 1;
    // `id` is for apps whose own translations of these questions use it.
    const values = { id: shortId(ids[0]), name: titleOf(resource, ids[0], row), count: ids.length };
    const question = resource.trash
      ? t(one ? 'list.confirm_trash' : 'list.confirm_trash_selected', values)
      : t(one ? 'list.confirm_delete' : 'list.confirm_delete_selected', values);
    ask({ label: t('actions.delete'), text: question, details: deleteImpact(resource, ids), danger: true, onYes: run });
  };

  return (
    <>
      <button type="button" className="btn-danger" disabled={running || ids.length === 0} onClick={confirm}>
        <Icon name="trash" />
        {t('actions.delete')}
      </button>
      {dialog}
    </>
  );
}
