import { useState } from 'react';
import Icon from '../../components/Icon';
import Tip from '../../components/Tip';
import useConfirm from '../../components/useConfirm';
import { deleteImpact } from './deleteImpact';
import { endpoint, type Id, request, type Resource, shortId, titleOf } from '../../api/api';
import { recordMessage, t } from '../../lib/i18n';
import { recordFailure } from '../record/recordFailure';

type Props = {
  resource: Resource;
  /** The records in the trash to act on. */
  ids: Id[];
  /** What this user may do with them. */
  can: { restore?: boolean; delete: boolean };
  /** Called when done, whether or not every record could be. */
  onDone: (gone: boolean, message?: string) => void;
  onError: (e: unknown) => void;
  /** Drawings only, for a table's row. */
  icons?: boolean;
  /** What to call a single record when asking about it. */
  name?: string;
};

/** Restore, and delete forever. */
export default function TrashButtons({ resource, ids, can, onDone, onError, icons, name }: Props) {
  const [running, setRunning] = useState(false);

  const { dialog, ask } = useConfirm();

  const run = async (gone: boolean) => {
    setRunning(true);
    let failed: unknown;
    // One at a time, going on past those that can't be.
    for (const id of ids) {
      await (gone
        ? request(`${endpoint(resource, id)}?forever=1`, 'DELETE')
        : request(`${endpoint(resource, id)}/restore`, 'POST')
      ).catch((e) => (failed ??= e));
    }
    setRunning(false);
    if (ids.length === 1) {
      if (failed) return onError(gone ? recordFailure(resource.name, 'delete_failed', failed) : failed);
      return onDone(gone, gone ? recordMessage(resource.name, 'deleted') : undefined);
    }
    onDone(gone);
    if (failed) onError(failed);
  };

  /** Ask first, but not to bring one record back: that undoes itself. */
  const confirm = (gone: boolean) => {
    const one = ids.length === 1;
    if (!gone && one) return void run(gone);
    ask({
      label: t(gone ? 'actions.delete_forever' : 'actions.restore'),
      text: gone
        ? t(one ? 'list.confirm_forever' : 'list.confirm_forever_selected', { id: ids[0], name: name ?? titleOf(resource, ids[0]), count: ids.length })
        : t('list.confirm_restore_selected', { count: ids.length }),
      danger: gone,
      details: gone ? deleteImpact(resource, ids, true) : undefined,
      onYes: () => run(gone),
    });
  };

  const button = (gone: boolean) => {
    const label = t(gone ? 'actions.delete_forever' : 'actions.restore');
    const off = running || ids.length === 0;
    if (!icons) {
      return (
        <button type="button" className={gone ? 'btn-danger' : 'btn'} disabled={off} onClick={() => confirm(gone)}>
          <Icon name={gone ? 'trash' : 'restore'} />
          {label}
        </button>
      );
    }
    return (
      <Tip text={label}>
        <button
          type="button"
          className={`btn-icon ${gone ? 'text-red-600 hover:bg-red-50 hover:text-red-700' : ''}`}
          aria-label={`${label} #${shortId(ids[0])}`}
          disabled={off}
          onClick={() => confirm(gone)}
        >
          <Icon name={gone ? 'trash' : 'restore'} />
        </button>
      </Tip>
    );
  };

  return (
    <>
      {can.restore && button(false)}
      {can.delete && button(true)}
      {dialog}
    </>
  );
}
