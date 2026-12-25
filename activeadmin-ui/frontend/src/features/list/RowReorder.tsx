import { type DragEvent, useState } from 'react';
import { type Id, type Resource, type Row, shortId } from '../../api/api';
import Icon from '../../components/Icon';
import { t } from '../../lib/i18n';

export type Reorder = {
  busy: boolean;
  move: (from: Id, to: Id) => void;
};

export function useRowReorder(rows: Row[], resource: Resource, reorder?: Reorder) {
  const [source, setSource] = useState<Id>();
  const sourceIndex = rows.findIndex(row => row.id === source);
  const position = resource.position;
  const canEdit = (row: Row) => (row._can ?? resource.can).update && !row._held_by &&
    position !== undefined && !row._hidden?.includes(position) && !row._locked?.includes(position);
  const canMove = (from: number, to: number) =>
    !!reorder && !reorder.busy && from >= 0 && from !== to && to >= 0 && to < rows.length &&
    rows.slice(Math.min(from, to), Math.max(from, to) + 1).every(canEdit);
  const move = (from: number, to: number) => {
    if (canMove(from, to)) reorder?.move(rows[from].id, rows[to].id);
  };
  const controls = (row: Row, index: number) => reorder && rows.length > 1 && canEdit(row) && (
    <span className="inline-flex items-center" data-row-control>
      <span
        aria-hidden="true"
        draggable={!reorder.busy}
        title={t('reorder.drag', { id: shortId(row.id) })}
        className="hidden cursor-grab p-1 text-slate-500 pointer-fine:inline-block"
        onDragStart={(event) => {
          event.dataTransfer.effectAllowed = 'move';
          event.dataTransfer.setData('text/plain', String(row.id));
          setSource(row.id);
        }}
        onDragEnd={() => setSource(undefined)}
      ><Icon name="grip" /></span>
      <button type="button" className="btn-icon" disabled={!canMove(index, index - 1)}
        aria-label={t('reorder.up', { id: shortId(row.id) })} onClick={() => move(index, index - 1)}>
        <Icon name="arrow-up" />
      </button>
      <button type="button" className="btn-icon" disabled={!canMove(index, index + 1)}
        aria-label={t('reorder.down', { id: shortId(row.id) })} onClick={() => move(index, index + 1)}>
        <Icon name="arrow-down" />
      </button>
    </span>
  );
  const dropProps = (index: number) => reorder && ({
    onDragOver: (event: DragEvent) => {
      if (canMove(sourceIndex, index)) {
        event.preventDefault();
        event.dataTransfer.dropEffect = 'move';
      }
    },
    onDrop: (event: DragEvent) => {
      if (source === undefined) return;
      event.preventDefault();
      move(sourceIndex, index);
      setSource(undefined);
    },
  });
  return { controls, dropProps };
}
