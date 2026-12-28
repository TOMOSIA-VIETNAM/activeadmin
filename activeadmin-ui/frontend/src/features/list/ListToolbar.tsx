import type { Dispatch, SetStateAction } from 'react';
import type { Resource } from '../../api/api';
import Icon from '../../components/Icon';
import { t } from '../../lib/i18n';
import Filters from './Filters';
import DynamicFilters from './DynamicFilters';
import { MAX_CONDITIONS } from './dynamic';
import type { FacetCounts } from './facets';
import type { useFilterDraft, useListQuery } from './useListQuery';

type Props = {
  resource: Resource;
  listQuery: ReturnType<typeof useListQuery>;
  filtering: ReturnType<typeof useFilterDraft>;
  /** The bar for picked rows lies over this one, so it takes no input. */
  inert: boolean;
  searchable: boolean;
  hasFilters: boolean;
  facetCounts: FacetCounts | undefined;
  unfolded: boolean;
  setUnfolded: Dispatch<SetStateAction<boolean>>;
  filterPanelId: string;
  onError: (e: unknown) => void;
};

/** Search, grouping and the filter box, over the rows. */
export function ListToolbar({ resource, listQuery, filtering, inert, searchable, hasFilters, facetCounts, unfolded, setUnfolded, filterPanelId, onError }: Props) {
  const {
    search, setSearch, showGroups, group, setGroup, groupable, setQuery, filterable, filters, conditions,
    applied, addCondition,
  } = listQuery;
  const { draft, filterBy, applyFilters } = filtering;

  return (
    <div inert={inert} className="col-start-1 row-start-1 flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-slate-200 px-3 py-2">
      {searchable && (
        <div className="relative min-w-0 flex-1 sm:w-full sm:max-w-xs sm:flex-none">
          <span className="pointer-events-none absolute inset-y-0 start-2.5 flex items-center text-slate-400">
            <Icon name="search" />
          </span>
          <input
            className="input ps-8"
            type="search"
            data-hotkey="search"
            aria-label={t('list.search')}
            placeholder={`${t('list.search')}…`}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
      )}
      {showGroups && (
        <label className="flex items-center gap-2 text-sm text-slate-600">
          {t('list.group_by')}
          <select
            className="input w-auto"
            value={group}
            onChange={(e) => {
              setGroup(e.target.value);
              setQuery((c) => ({ ...c, page: 1 }));
            }}
          >
            <option value="">{t('list.no_group')}</option>
            {groupable.map((key) => (
              <option key={key} value={key}>{resource.fields.find((f) => f.key === key)?.label ?? key}</option>
            ))}
          </select>
        </label>
      )}
      {hasFilters && (
        <>
          <button
            type="button"
            className="btn"
            aria-expanded={unfolded}
            aria-controls={filterPanelId}
            onClick={() => setUnfolded((open) => !open)}
          >
            <Icon name="filter" />
            {t('list.filters')}
            {applied > 0 && (
              <span className="rounded-full bg-brand-button px-1.5 text-xs font-semibold text-on-dark">{applied}</span>
            )}
          </button>
          <form
            data-filters
            id={filterPanelId}
            className={unfolded ? 'flex w-full flex-wrap items-center gap-x-4 gap-y-2' : 'hidden'}
            onSubmit={(e) => {
              e.preventDefault();
              if (resource.defer_filters) applyFilters();
            }}
          >
            <Filters
              resource={resource}
              fields={filterable}
              values={resource.defer_filters ? draft : filters}
              counts={facetCounts}
              onChange={filterBy}
              onError={onError}
            />
            {resource.defer_filters && (
              <button type="submit" className="btn-primary">{t('list.apply_filters')}</button>
            )}
            {resource.dynamic_filters && (
              <DynamicFilters
                resource={resource}
                full={conditions.length >= MAX_CONDITIONS}
                onAdd={addCondition}
                onError={onError}
              />
            )}
          </form>
        </>
      )}
    </div>
  );
}
