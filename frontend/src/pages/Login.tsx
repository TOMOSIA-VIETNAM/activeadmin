import { type FormEvent, useState } from 'react';
import { ApiError, request, session } from '../api/api';
import Mark from '../components/Mark';
import ThemeSwitcher from '../components/ThemeSwitcher';
import { t } from '../lib/i18n';
import LocaleSwitcher from '../app/LocaleSwitcher';

export default function Login({ notice, hostLogin, onLogin }: { notice: string; hostLogin?: string; onLogin: () => void }) {
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState(notice);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (hostLogin) return;
    setError('');
    request<{ token: string }>('/api/auth/login', 'POST', { email, password })
      .then(({ token }) => {
        session.set(token);
        onLogin();
      })
      .catch((e) =>
        setError(e instanceof ApiError && e.status === 401 ? t('login.failed') : e.message),
      );
  };

  return (
    <main className="flex min-h-screen items-center justify-center px-4">
      <form onSubmit={submit} noValidate className="card w-full max-w-sm space-y-4 p-6">
        <div className="flex flex-col items-center gap-2">
          <Mark title={document.title} />
          <h1 className="text-lg font-semibold">{t('login.title', { name: document.title })}</h1>
        </div>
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
        <div className="flex justify-center empty:hidden">
          <LocaleSwitcher />
        </div>
        <div className="flex justify-center empty:hidden">
          <ThemeSwitcher />
        </div>
      </form>
    </main>
  );
}
