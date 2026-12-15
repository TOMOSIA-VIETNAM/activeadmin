import { type Resource, type Row, shortId } from '../api';
import Icon from '../components/Icon';
import Tip from '../components/Tip';
import { t } from '../i18n';
import TrashButtons from '../TrashButtons';

type Props = {
  resource: Resource;
  row: Row;
  /** The address of the resource's pages. */
  base: string;
  /** What may be done to a row in the trash. */
  bin: { restore: boolean; delete: boolean };
  /** Told when a row in the trash was restored or deleted for good. */
  onForget: (row: Row) => void;
  onRemove: (row: Row) => void;
  onError: (e: unknown) => void;
};

/** The icons at the end of a row: view, edit, duplicate and delete; or, in the trash, view, restore and delete. */
export default function RowActions({ resource, row, base, bin, onForget, onRemove, onError }: Props) {
  return (
  <td className="sticky right-0 whitespace-nowrap bg-white px-3 py-1 text-right group-hover/row:bg-slate-50">
    {row._trashed ? (
      <span className="inline-flex items-center">
        <Tip text={t('actions.view')}>
          <a href={`${base}/${row.id}`} className="btn-icon" aria-label={`${t('actions.view')} #${shortId(row.id)}`}>
            <Icon name="eye" />
          </a>
        </Tip>
        <TrashButtons
          icons
          resource={resource}
          ids={[row.id]}
          can={row._can ?? bin}
          onDone={() => onForget(row)}
          onError={onError}
        />
      </span>
    ) : (
      <span className="inline-flex items-center">
        {/* A phone has room for two; the ID and the name open the record. */}
        <Tip text={t('actions.view')} className="inline-flex max-sm:hidden">
          <a href={`${base}/${row.id}`} className="btn-icon" aria-label={`${t('actions.view')} #${shortId(row.id)}`}>
            <Icon name="eye" />
          </a>
        </Tip>
        {(row._can ?? resource.can).update && (
          <Tip text={t('actions.edit')}>
            <a href={`${base}/${row.id}/edit`} className="btn-icon" aria-label={`${t('actions.edit')} #${shortId(row.id)}`}>
              <Icon name="edit" />
            </a>
          </Tip>
        )}
        {resource.duplicate && (
          <Tip text={t('actions.duplicate')} className="inline-flex max-sm:hidden">
            <a href={`${base}/new?copy=${row.id}`} className="btn-icon" aria-label={`${t('actions.duplicate')} #${shortId(row.id)}`}>
              <Icon name="copy" />
            </a>
          </Tip>
        )}
        {(row._can ?? resource.can).delete && (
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
      </span>
    )}
  </td>
  );
}
