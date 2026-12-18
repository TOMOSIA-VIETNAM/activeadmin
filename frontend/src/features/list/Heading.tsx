import KeyHint from '../../components/KeyHint';
import { type ActionParent, type NoticeContent, type Resource } from '../../api/api';
import Actions from '../actions/Actions';
import Icon from '../../components/Icon';
import EditorLink from '../../components/EditorLink';
import type { ReactNode } from 'react';
import { t } from '../../lib/i18n';

type Props = {
  resource: Resource;
  /** Set when listing the rows that point at a record, on that record's page. */
  related: boolean;
  parent?: ActionParent;
  headingInPanel?: boolean;
  reload?: () => void;
  loading?: boolean;
  trashed: boolean;
  /** Whether a new record can be added, and where. */
  canAdd: boolean;
  newPage: string;
  onTrash: (shown: boolean) => void;
  onExport: () => void;
  /** The menu to choose the columns, if the user may. */
  columnsMenu?: ReactNode;
  /** The menu of saved views, if the app keeps them. */
  viewsMenu?: ReactNode;
  relatedAction?: ReactNode;
  layoutMenu?: ReactNode;
  /** Told when an action that doesn't need rows has run. */
  onDone: (message: NoticeContent) => void;
  onError: (e: unknown) => void;
};

/** The title of the list and the buttons beside it. */
export default function Heading({ resource, related, parent, headingInPanel, reload, loading, trashed, canAdd, newPage, onTrash, onExport, columnsMenu, viewsMenu, relatedAction, layoutMenu, onDone, onError }: Props) {
  return (
    <>
    <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
      {!headingInPanel && (
        <div className="min-w-0">
          {related ? (
            <h2 className="text-lg font-semibold">{resource.label}</h2>
          ) : (
            <h1 className="text-xl font-bold tracking-tight text-slate-900">
              {resource.label}
              {trashed && <span className="font-medium text-slate-500"> / {t('list.trash')}</span>}
            </h1>
          )}
          {resource.description && <p className="mt-1 text-sm wrap-anywhere text-slate-600">{resource.description}</p>}
        </div>
      )}
      <div className={`flex flex-wrap gap-2 ${headingInPanel ? 'ml-auto' : ''}`}>
        {reload && <button type="button" className="btn" onClick={reload} disabled={loading}>
          {t('related_panel.reload', { resource: resource.label })}
        </button>}
        <EditorLink url={resource.editor_url} />
        {!related && resource.trash && (
          <button
            type="button"
            className={trashed ? 'btn bg-slate-200' : 'btn'}
            aria-pressed={trashed}
            onClick={() => onTrash(!trashed)}
          >
            <Icon name="trash" />
            {t('list.trash')}
          </button>
        )}
        {viewsMenu}
        {layoutMenu}
        {columnsMenu}
        {!related && resource.exportable && (
          <button type="button" className="btn" onClick={onExport}>
            <Icon name="download" />
            {t('actions.export')}
          </button>
        )}
        {!trashed && (
          <Actions
            resource={resource}
            parent={parent}
            standalone
            view="index"
            // What's picked stays: the action didn't run on it.
            onDone={onDone}
            onError={onError}
          />
        )}
        {relatedAction}
        {canAdd && (
          <a data-hotkey={related ? undefined : "create"} href={newPage} className="btn-primary">
            <Icon name="plus" />
            {t('actions.new')} {!related && <KeyHint action="create" />}
          </a>
        )}
      </div>
    </div>
    {!related && trashed && (
      <div role="status" className="mb-3 flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber-300 bg-amber-50 px-4 py-2 text-sm text-amber-900">
        {t('list.viewing_trash')}
        <button type="button" className="btn" onClick={() => onTrash(false)}>
          <Icon name="back" />
          {t('list.leave_trash', { resource: resource.label })}
        </button>
      </div>
    )}
    </>
  );
}
