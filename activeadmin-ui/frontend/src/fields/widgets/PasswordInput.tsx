import { type InputHTMLAttributes, useState } from 'react';
import { t } from '../../lib/i18n';

/** A password box, with a button to show what's typed if asked for. */
export default function PasswordInput({ revealable, ...input }: InputHTMLAttributes<HTMLInputElement> & { revealable?: boolean }) {
  const [shown, setShown] = useState(false);
  const box = <input {...input} type={shown ? 'text' : 'password'} autoComplete={input.autoComplete ?? 'new-password'} />;
  if (!revealable) return box;
  return (
    <span className="flex items-center gap-2">
      {box}
      <button type="button" className="btn" aria-pressed={shown} onClick={() => setShown(!shown)}>
        {t(shown ? 'form.hide_password' : 'form.show_password')}
      </button>
    </span>
  );
}
