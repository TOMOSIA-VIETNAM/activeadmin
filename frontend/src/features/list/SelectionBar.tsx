import type { Dispatch, SetStateAction } from 'react';
import { type NoticeContent, type List as Page, type Resource, type Row, titleOf } from '../../api/api';
import { t } from '../../lib/i18n';
import Actions from '../actions/Actions';
import BulkDelete from './BulkDelete';
import BulkEdit from './BulkEdit';
import TrashButtons from './TrashButtons';
import type { useSelection } from './useSelection';

/** Where the bar for picked rows goes on a narrow screen. */
const PHONE_DOCK = 'max-sm:fixed max-sm:inset-x-0 max-sm:bottom-0 max-sm:z-20 max-sm:border-t max-sm:shadow-lg';

type Props = {
  resource: Resource;
  /** The record whose page the list is on, if it is on one. */
  parent: { resource: string; id: string; key: string } | undefined;
  selection: ReturnType<typeof useSelection>;
  picked: Row[];
  setPicked: Dispatch<SetStateAction<Row[]>>;
  gathering: boolean;
  data: Page | undefined;
  trashed: boolean | undefined;
  toolbar: boolean;
  docked: boolean;
  bin: { restore: boolean; delete: boolean };
  bulk: boolean;
  canDelete: boolean;
  /** After an action on the picked rows. */
  onDone: (message: NoticeContent) => void;
  onError: (e: unknown) => void;
};

/** What can be done with the picked rows. */
export function SelectionBar({ resource, parent, selection, picked, setPicked, gathering, data, trashed, toolbar, docked, bin, bulk, canDelete, onDone: done, onError }: Props) {
  const {
    selected, judged, runnable, reach, tooMany, many, matching, offerAll, unseen, pickAll,
  } = selection;
  const barPosition = toolbar ? 'col-start-1 row-start-1 sm:z-10' : 'min-h-12';

  return (
    <div className={`${barPosition} ${docked ? PHONE_DOCK : toolbar ? 'max-sm:hidden sm:invisible' : ''} flex flex-wrap content-center items-center gap-2 border-b border-slate-200 px-3 py-2 text-sm ${selected.length > 0 ? 'bg-brand-50' : 'bg-white'}`}>
      <span className="text-slate-500">{t('list.selected', { count: selected.length })}</span>
      {offerAll &&
        (matching !== undefined && matching > reach ? (
          <span className="text-slate-500">
            {data?.total === null
              ? t('list.too_many_matching', { max: reach })
              : t('list.too_many_to_select', { count: matching, max: reach })}
          </span>
        ) : (
          <button type="button" className="cursor-pointer font-medium text-brand-600 hover:underline" disabled={gathering} onClick={pickAll}>
            {matching === undefined ? t('list.select_all_uncounted') : t('list.select_all_matching', { count: matching })}
          </button>
        ))}
      {selected.length > 0 && (
        <button type="button" className="cursor-pointer text-brand-600 hover:underline" onClick={() => setPicked([])}>
          {t('list.clear_selection')}
        </button>
      )}
      {tooMany && <span className="text-red-700">{t('list.too_many_selected', { max: reach })}</span>}
      <fieldset disabled={tooMany} className="contents">
        {trashed ? (
          <TrashButtons resource={resource} ids={selected} name={picked.length === 1 ? titleOf(resource, picked[0].id, picked[0]) : undefined} can={bin} onDone={(_, message) => done(message ?? '')} onError={onError} />
        ) : (
          <>
            {bulk && !many && <BulkEdit resource={resource} ids={selected} onDone={done} onError={onError} />}
            <Actions resource={resource} parent={parent} ids={selected} view="index" confirm={unseen} only={many ? resource.actions.filter((a) => a.background).map((a) => a.key) : runnable} rows={judged} onDone={done} onError={onError} />
            {canDelete && !many && (
              <BulkDelete resource={resource} ids={selected} row={picked.length === 1 ? picked[0] : undefined} onDone={done} onError={onError} />
            )}
          </>
        )}
      </fieldset>
    </div>
  );
}
