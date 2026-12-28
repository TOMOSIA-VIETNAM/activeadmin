import { type ActionParent, type NoticeContent, type Resource, type Row, shortId, titleOf } from '../../api/api';
import Actions from '../actions/Actions';
import Icon from '../../components/Icon';
import Tip from '../../components/Tip';
import { t } from '../../lib/i18n';
import TrashButtons from './TrashButtons';
import { relatedRecordPath, withTrail } from '../record/relatedTrail';
import type { ReactNode } from 'react';

type Props = {
  resource: Resource;
  parent?: ActionParent;
  row: Row;
  /** The address of the resource's pages. */
  base: string;
  /** The record's detail page, which can belong to a typed resource. */
  view: string;
  trail: string[];
  /** What may be done to a row in the trash. */
  bin: { restore: boolean; delete: boolean };
  /** False when this list may not offer Delete. */
  deletable?: boolean;
  /** Told when a row in the trash was restored or deleted for good. */
  onForget: (row: Row, message?: string) => void;
  onRemove: (row: Row) => void;
  onActionDone: (message: NoticeContent) => void;
  onError: (e: unknown) => void;
  card?: boolean;
  showView?: boolean;
  extra?: ReactNode;
};

/** The icons at the end of a row: view, edit, duplicate and delete; or, in the trash, view, restore and delete. */
export default function RowActions({ resource, parent, row, base, view, trail, bin, deletable = true, onForget, onRemove, onActionDone, onError, card, showView, extra }: Props) {
  const wideAction = card ? 'inline-flex' : 'inline-flex max-sm:hidden';
  const custom = resource.row_actions?.filter((key) => !row._can || row._can.actions.includes(key));
  const groupLabel = t('list.row_controls_for', { id: shortId(row.id) });
  return row._trashed ? (
    <span role="group" aria-label={groupLabel} className="inline-flex items-center">
      <Tip text={t('actions.view')}>
        <a href={view} className="btn-icon" aria-label={`${t('actions.view')} #${shortId(row.id)}`}>
          <Icon name="eye" />
        </a>
      </Tip>
      <TrashButtons
        icons
        name={titleOf(resource, row.id, row)}
        resource={resource}
        ids={[row.id]}
        can={row._can ?? bin}
        onDone={(_, message) => onForget(row, message)}
        onError={onError}
      />
    </span>
  ) : (
    <div role="group" aria-label={groupLabel} className={`inline-flex items-center ${card ? 'flex-wrap' : ''}`}>
      {!!custom?.length && (
        <div className="inline-flex flex-wrap gap-1">
          <Actions resource={resource} parent={parent} ids={[row.id]} view="index" only={custom} compact={!card} onDone={onActionDone} onError={onError} />
        </div>
      )}
      <Tip text={t('actions.view')} className={showView ? "inline-flex" : wideAction}>
        <a href={view} className="btn-icon" aria-label={`${t('actions.view')} #${shortId(row.id)}`}>
          <Icon name="eye" />
        </a>
      </Tip>
      {(row._can ?? resource.can).update && (
        <Tip text={t('actions.edit')}>
          <a href={relatedRecordPath(resource, row.id, trail, true)} className="btn-icon" aria-label={`${t('actions.edit')} #${shortId(row.id)}`}>
            <Icon name="edit" />
          </a>
        </Tip>
      )}
      {resource.duplicate && (
        <Tip text={t('actions.duplicate')} className={wideAction}>
          <a href={withTrail(`${base}/new?copy=${encodeURIComponent(row.id)}`, trail)} className="btn-icon" aria-label={`${t('actions.duplicate')} #${shortId(row.id)}`}>
            <Icon name="copy" />
          </a>
        </Tip>
      )}
      {extra}
      {deletable && (row._can ?? resource.can).delete && (
        <Tip text={t('actions.delete')}>
          <button
            type="button"
            className="btn-icon text-red-600 hover:bg-red-50 hover:text-red-700"
            aria-label={`${t('actions.delete')} #${shortId(row.id)}`}
            onClick={() => onRemove(row)}
          >
            <Icon name="trash" />
          </button>
        </Tip>
      )}
    </div>
  );
}
