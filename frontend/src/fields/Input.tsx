import { useRef, useState } from 'react';
import { t } from '../lib/i18n';
import { componentFor } from './Custom';
import Custom from './Custom';
import { withParents } from './values/depends';
import FocalPointInput from './widgets/FocalPointInput';
import { useChoices } from './values/choices';
import { takes, type InputProps } from './inputs';
import { filled, translationsOf } from './values/translations';

export function Input(given: InputProps) {
  if (given.field.translations?.length) return <Translated {...given} />;
  return <Plain {...given} />;
}

/** A field with a text for each language: one tab for each, the same input in all. */
function Translated(props: InputProps) {
  const languages = props.field.translations!;
  const [shown, setShown] = useState(languages[0]);
  const texts = translationsOf(props.value);
  // Each language is the plain field, whose value is one text.
  const single = { ...props.field, translations: undefined, required: props.field.required && shown === languages[0] };
  return (
    <div>
      <div role="tablist" aria-label={t('translations.tabs')} className="mb-1.5 flex gap-1 text-xs">
        {languages.map((language) => (
          <button
            key={language}
            type="button"
            role="tab"
            aria-selected={language === shown}
            title={filled(texts, language) ? undefined : t('translations.missing')}
            className={`rounded px-2 py-0.5 font-medium uppercase ${language === shown ? 'bg-ink text-on-dark' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
            onClick={() => setShown(language)}
          >
            {language}
            {!filled(texts, language) && <span aria-hidden className="ms-1 opacity-60">·</span>}
          </button>
        ))}
      </div>
      {/* Drawn again for each language, so an editor starts fresh. */}
      <Plain
        key={shown}
        {...props}
        field={single}
        value={texts[shown] ?? ''}
        onChange={(text) => props.onChange({ ...texts, [shown]: text })}
      />
    </div>
  );
}

function Plain(given: InputProps) {
  // Choices that follow other fields are asked for with what those say.
  const props = { ...given, choicesUrl: withParents(given.choicesUrl, given.field, given.record) };
  const { field, value, onChange } = props;
  const edit = componentFor(field)?.edit;
  // Drawn once, so call whatever `onChange` is current by then.
  const latest = useRef(onChange);
  latest.current = onChange;
  const builtIn = field.dynamic && props.choicesUrl ? <Offered {...props} /> : <BuiltIn {...props} />;
  if (!edit) return builtIn;
  return (
    <Custom
      redraw={field.key}
      draw={(el) => edit(el, value, (v) => latest.current(v), { field, id: props.controlId ?? field.key })}
      fallback={builtIn}
    />
  );
}

/** A `select_from`, with the choices as they are now rather than at sign-in. */
function Offered(props: InputProps) {
  const { first } = useChoices(props.choicesUrl, props.onError);
  if (!first && props.field.depends_on?.length) {
    return <p role="status" className="py-2 text-sm text-slate-500">{t('app.loading')}</p>;
  }
  const options = first?.map((c) => ({ value: String(c.id), label: c.label, group: c.group }));
  return <BuiltIn {...props} field={options ? { ...props.field, options } : props.field} />;
}
function BuiltIn(props: InputProps) {
  if (props.field.focal_of) return <FocalPointInput {...props} />;
  return takes[props.field.kind](props);
}
