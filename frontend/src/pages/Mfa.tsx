import { apiPath } from '../lib/panelPath';
import { type FormEvent, useEffect, useState } from 'react';
import { ApiError, request, session } from '../api/api';
import Mark from '../components/Mark';
import { t } from '../lib/i18n';

type Props = {
  /** Give the code (`verify`), or set it up (`setup`). */
  step: 'verify' | 'setup';
  onDone: () => void;
  /** Leave without it: sign out, or close when it was asked for from the menu. */
  onLeave: () => void;
  leaveLabel: string;
  leaveError?: string;
  /** Only the form, for a dialog over the page. */
  overlay?: boolean;
};

type Setup = { secret: string; uri: string; qr: string | null };

/** The second step of signing in, or turning it on. */
export default function Mfa({ step, onDone, onLeave, leaveLabel, leaveError, overlay }: Props) {
  const [code, setCode] = useState('');
  const [error, setError] = useState('');
  const [setup, setSetup] = useState<Setup>();
  const [recovery, setRecovery] = useState<string[]>();

  useEffect(() => {
    if (step !== 'setup') return;
    request<Setup>(apiPath('mfa/setup'), 'POST', {})
      .then(setSetup)
      .catch((e) => setError(e.message));
  }, [step]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    setError('');
    const path = step === 'verify' ? 'verify' : 'enable';
    request<{ token: string; recovery_codes?: string[] }>(apiPath(`mfa/${path}`), 'POST', { code })
      .then(({ token, recovery_codes }) => {
        session.setProof(token);
        if (recovery_codes) setRecovery(recovery_codes);
        else onDone();
      })
      .catch((e) => {
        setCode('');
        setError(e instanceof ApiError ? (e.fields.code ?? e.message) : e.message);
      });
  };

  if (recovery) {
    return (
      <Shell title={t('mfa.recovery_title')} overlay={overlay}>
        <p className="text-sm text-slate-600">{t('mfa.recovery_text')}</p>
        <ul className="grid grid-cols-2 gap-x-4 gap-y-1 rounded-md bg-slate-50 p-3 font-mono text-sm" aria-label={t('mfa.recovery_title')}>
          {recovery.map((c) => (
            <li key={c}>{c}</li>
          ))}
        </ul>
        <button type="button" className="btn-primary w-full justify-center" onClick={onDone}>
          {t('mfa.saved')}
        </button>
      </Shell>
    );
  }

  return (
    <Shell title={step === 'verify' ? t('mfa.verify_title') : t('mfa.setup_title')} onSubmit={submit} overlay={overlay}>
      <p className="text-sm text-slate-600">{step === 'verify' ? t('mfa.verify_text') : t('mfa.setup_text')}</p>
      {step === 'setup' && setup && (
        <div className="flex flex-col items-center gap-2">
          {setup.qr && <img alt="" className="size-48" src={`data:image/svg+xml;base64,${btoa(setup.qr)}`} />}
          <p className="text-xs text-slate-500">{t('mfa.secret')}</p>
          <code className="select-all break-all text-sm">{setup.secret}</code>
        </div>
      )}
      <label className="block text-sm font-medium">
        {t('mfa.code')}
        <input
          className="input mt-1"
          inputMode="text"
          autoComplete="one-time-code"
          autoFocus
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
      </label>
      {(leaveError || error) && <p role="alert" className="text-sm text-red-600">{leaveError || error}</p>}
      <button type="submit" className="btn-primary w-full justify-center" disabled={!code.trim() || (step === 'setup' && !setup)}>
        {step === 'verify' ? t('mfa.verify') : t('mfa.turn_on')}
      </button>
      <button type="button" className="w-full cursor-pointer text-sm text-slate-500 hover:underline" onClick={onLeave}>
        {leaveLabel}
      </button>
    </Shell>
  );
}

function Shell({ title, onSubmit, overlay, children }: { title: string; onSubmit?: (e: FormEvent) => void; overlay?: boolean; children: React.ReactNode }) {
  if (overlay) {
    return (
      <form onSubmit={onSubmit} noValidate className="space-y-4">
        <h3 className="font-semibold">{title}</h3>
        {children}
      </form>
    );
  }
  return (
    <main className="flex min-h-screen items-center justify-center px-4">
      <form onSubmit={onSubmit} noValidate className="card w-full max-w-sm space-y-4 p-6">
        <div className="flex flex-col items-center gap-2">
          <Mark title={document.title} />
          <h1 className="text-lg font-semibold">{title}</h1>
        </div>
        {children}
      </form>
    </main>
  );
}
