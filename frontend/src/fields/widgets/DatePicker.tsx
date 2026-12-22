import { useId, useState } from 'react';
import Icon from '../../components/Icon';
import { locale, rtl, t } from '../../lib/i18n';
import { dateAt, daysIn, isoDay, limitDate, monthOf } from '../values/calendar';
import { boxOf, type InputProps, type Take } from '../inputs/types';

function DatePicker({ field, controlId, value, onChange }: InputProps) {
  const text = String(value ?? '');
  const picker = field.date_picker;
  const min = limitDate(picker?.min_date);
  const max = limitDate(picker?.max_date);
  const [month, setMonth] = useState(() => monthOf(text));
  const [open, setOpen] = useState(false);
  const popup = useId();
  const first = picker?.first_day_of_week ?? 1;
  // The grid and submitted ISO date share Gregorian arithmetic.
  const format = { calendar: 'gregory', timeZone: 'UTC' };
  const names = new Intl.DateTimeFormat(locale(), { ...format, weekday: 'short' });
  const dateName = new Intl.DateTimeFormat(locale(), { ...format, dateStyle: 'full' });
  const dayNumber = new Intl.NumberFormat(locale(), { useGrouping: false });
  const move = (amount: number) => setMonth(dateAt(month.getUTCFullYear(), month.getUTCMonth() + amount, 1));
  const choose = (day: string) => {
    onChange(day);
    setOpen(false);
  };
  return (
    <div className="space-y-2">
      <div className="flex items-center gap-2">
        <input {...boxOf(field, controlId)} lang={locale()} type="date" data-own-calendar={picker ? true : undefined} min={min} max={max} value={text} onChange={(event) => onChange(event.target.value)} />
        {picker && (
          <button type="button" className="btn-icon shrink-0 border border-slate-300 pointer-coarse:size-10" aria-label={t('calendar.open')} title={t('calendar.open')} aria-expanded={open} aria-controls={popup} onClick={() => {
            if (!open) setMonth(monthOf(text || min || max || ''));
            setOpen(!open);
          }}><Icon name="calendar" /></button>
        )}
      </div>
      {picker && open && (
        <div id={popup} role="group" aria-label={t('calendar.open')} className="w-full max-w-72 space-y-1 rounded border border-slate-200 p-2 text-sm">
          <div className="flex items-center justify-between gap-2">
            <button type="button" className="btn" aria-label={t('calendar.previous')} onClick={() => move(-1)}><span aria-hidden dir="ltr">{rtl() ? '›' : '‹'}</span></button>
            <span role="status">{month.toLocaleDateString(locale(), { ...format, month: 'long', year: 'numeric' })}</span>
            <button type="button" className="btn" aria-label={t('calendar.next')} onClick={() => move(1)}><span aria-hidden dir="ltr">{rtl() ? '‹' : '›'}</span></button>
          </div>
          <div className="grid grid-cols-7 text-center">
            {Array.from({ length: 7 }, (_, index) => {
              // Jan 1970 starts on Thursday. Its fourth day is Sunday.
              const weekday = dateAt(1970, 0, 4 + (first + index) % 7);
              return <span key={index} className="py-1 text-xs text-slate-500">{names.format(weekday)}</span>;
            })}
            {daysIn(month, first).map((day, index) => {
              if (!day) return <span key={index} />;
              const key = isoDay(day);
              const disabled = Boolean((min && key < min) || (max && key > max) || picker.disabled_dates.includes(key));
              return <button key={index} type="button" disabled={disabled} aria-label={dateName.format(day)} aria-pressed={key === text}
                className="min-h-8 rounded hover:bg-brand-50 aria-pressed:bg-brand-100 disabled:text-slate-400"
                onClick={() => choose(key)}>{dayNumber.format(day.getUTCDate())}</button>;
            })}
          </div>
          {!field.required && <button type="button" className="btn" onClick={() => choose('')}>{t('calendar.clear')}</button>}
        </div>
      )}
    </div>
  );
}

export const calendarDate: Take = (props) => <DatePicker {...props} />;
