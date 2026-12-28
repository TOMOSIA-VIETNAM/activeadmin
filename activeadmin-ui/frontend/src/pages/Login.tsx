import { type FormEvent, useState } from 'react';
import { ApiError, LOGIN, request, session } from '../api/api';
import Mark from '../components/Mark';
import ThemeSwitcher from '../components/ThemeSwitcher';
import { t } from '../lib/i18n';
import LocaleSwitcher from '../app/LocaleSwitcher';

type Props = {
  notice: string;
  hostLogin?: string;
  onLogin: () => void;
  /** Only the form, for a dialog over the page. */
  overlay?: boolean;
};

export default function Login({ notice, hostLogin, onLogin, overlay }: Props) {
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState(notice);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (hostLogin) return;
    setError('');
    request<{ token: string }>(LOGIN, 'POST', { email, password })
      .then(({ token }) => {
        session.set(token);
        onLogin();
      })
      .catch((e) =>
        setError(e instanceof ApiError && e.status === 401 ? t('login.failed') : e.message),
      );
  };

  const fields = (
    <>
      {!hostLogin && (
        <>
          <label className="block text-sm font-medium">
            {t('login.email')}
            <input className="input mt-1" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
          </label>
          <label className="block text-sm font-medium">
            {t('login.password')}
            <input className="input mt-1" type="password" value={password} onChange={(e) => setPassword(e.target.value)} />
          </label>
        </>
      )}
      {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
      {hostLogin ? (
        <button type="button" className="btn-primary w-full justify-center" onClick={() => location.assign(hostLogin)}>
          {t('login.host_sign_in')}
        </button>
      ) : (
        <button type="submit" className="btn-primary w-full justify-center">{t('actions.sign_in')}</button>
      )}
    </>
  );
  if (overlay) return <form onSubmit={submit} noValidate className="space-y-4">{fields}</form>;

  return (
    <main className="flex min-h-screen items-center justify-center px-4">
      <div className="absolute end-4 top-4 flex items-center gap-1">
        <LocaleSwitcher />
        <ThemeSwitcher />
      </div>
      <form onSubmit={submit} noValidate className="card w-full max-w-sm space-y-4 p-6">
        <div className="flex flex-col items-center gap-2">
          <Mark title={document.title} />
          <h1 className="text-lg font-semibold">{t('login.title', { name: document.title })}</h1>
        </div>
        {fields}
      </form>
    </main>
  );
}
