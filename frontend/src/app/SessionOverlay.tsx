import { useState } from 'react';
import { ApiError, type Meta, request, session } from '../api/api';
import { sameSubject } from '../api/identity';
import Dialog from '../components/Dialog';
import { t } from '../lib/i18n';
import { apiPath } from '../lib/panelPath';
import Login from '../pages/Login';
import Mfa from '../pages/Mfa';
import { hasUnsaved, release } from './route';

/** Why the page can't go on: the session expired, or an impersonation ended. */
export type Halt = 'signin' | 'host' | 'ended';

type Props = {
  halt: Halt;
  /** The signed-in user's name, for tokens that don't say whose they are. */
  user: string | null;
  hostLogin?: string;
  /** The same user is back. */
  onResume: () => void;
  /** Close and keep the page, to copy from it. */
  onStay: () => void;
  /** There is a page to stay on. */
  canStay: boolean;
  onSignOut: () => void;
};

const reload = () => {
  release();
  location.reload();
};

/** A dialog over the page, which stays as it was underneath. */
export default function SessionOverlay({ halt, user, hostLogin, onResume, onStay, canStay, onSignOut }: Props) {
  // Escape pressed twice closes a dialog whatever it says: open it again.
  const [opened, setOpened] = useState(0);
  const [mfa, setMfa] = useState<'verify' | 'setup'>();
  const [error, setError] = useState('');

  const signedIn = async () => {
    const same = sameSubject(session.pinned(), session.get());
    if (same === false) return reload();
    session.pin();
    try {
      const meta = await request<Meta>(apiPath('meta'));
      if (same === undefined && (!user || meta.user !== user)) return reload();
      onResume();
    } catch (e) {
      if (e instanceof ApiError && e.status === 403 && e.mfa) setMfa(e.mfa);
      else if (e instanceof ApiError && e.status === 403) reload();
      else setError((e as Error).message);
    }
  };

  if (halt === 'signin') {
    return (
      <Dialog key={opened} formless preventCancel title={t('session.expired_title')} onCancel={() => setOpened((n) => n + 1)}>
        {mfa ? (
          <Mfa overlay step={mfa} leaveLabel={t('actions.sign_out')} leaveError={error} onLeave={onSignOut}
            onDone={() => { setMfa(undefined); void signedIn(); }} />
        ) : (
          <>
            {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
            <Login overlay notice="" onLogin={() => void signedIn()} />
          </>
        )}
      </Dialog>
    );
  }

  const ended = halt === 'ended';
  return (
    <Dialog key={opened} formless title={t(ended ? 'session.ended_title' : 'session.expired_title')}
      preventCancel={!canStay} onCancel={canStay ? onStay : () => setOpened((n) => n + 1)}>
      <p>{t(ended ? 'session.ended' : 'session.leave')}</p>
      {ended && hasUnsaved() && <p role="alert" className="text-red-600">{t('session.unsaved')}</p>}
      <div className="flex justify-end gap-2">
        {canStay && <button type="button" className="btn" onClick={onStay}>{t('session.stay')}</button>}
        <button type="button" className="btn-primary" onClick={() => {
          if (ended || !hostLogin) return reload();
          release();
          location.assign(hostLogin);
        }}>{t(ended ? 'session.reload' : 'login.host_sign_in')}</button>
      </div>
    </Dialog>
  );
}
