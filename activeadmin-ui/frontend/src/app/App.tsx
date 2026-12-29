import { apiPath, clusterPath, inEmbed, setResourceClusters } from '../lib/panelPath';
import Crumbs, { BreadcrumbStart } from '../components/Crumbs';
import { useEffect, useId, useRef, useState, lazy, Suspense } from 'react';
import { type NoticeContent, ApiError, endHostSession, type Meta, request, session } from '../api/api';
import { hostSession } from '../api/session';
import { flush } from '../lib/undo';
import SessionOverlay, { type Halt } from './SessionOverlay';
import { bindTenant, rememberTenant, type TenantChoice } from '../api/tenant';
import { forgetTrails } from '../features/list/browse';
import Notifications from '../features/notifications/Notifications';
import Assistant from '../features/assistant/Assistant';
import LinkedAction from '../features/actions/LinkedAction';
import CustomPage from '../pages/CustomPage';
import Mfa from '../pages/Mfa';
import StatusPage from '../pages/StatusPage';
import Roles from '../pages/Roles';
import Skeleton from '../components/Skeleton';
import Dashboard from '../features/dashboard/Dashboard';
import { NotFoundPage } from '../pages/ErrorPage';
import Form from '../features/record/Form';
import Single from '../features/record/Single';
import { type Locale, setLocale, t } from '../lib/i18n';
import Callouts from '../components/Callouts';
import { setDisplay } from '../lib/display';
import { setColumnsOwner } from '../features/list/chosenColumns';
import { setNoticeTimeout } from '../lib/noticeTimeout';
import { setRealtime } from '../lib/realtime';
import List from '../features/list/List';
import Login from '../pages/Login';
import { shortcutsOf } from './Menu';
import Sidebar from './Sidebar';
import GlobalSearch from './GlobalSearch';
import Icon from '../components/Icon';
import Tip from '../components/Tip';
import { recall, remember } from '../lib/stored';
import BackToTop from './BackToTop';
import HotkeyPanel from './HotkeyPanel';
import KeyHint, { HotkeySettings } from '../components/KeyHint';
import Notice from '../components/Notice';
import JobsPanel from '../components/JobsPanel';
import UndoToasts from '../components/UndoToasts';
import { place } from './place';
import { canonicalizeResourcePath, href, mayLeave, NAVIGATED, readRoute, release, takeMessage, SIGNED_IN_AGAIN } from './route';
import Show from '../features/record/Show';
import AuditLog from '../features/record/AuditLog';
import UserMenu from './UserMenu';
import ThemeSwitcher from '../components/ThemeSwitcher';
import { setAppearance } from '../lib/appearance';

const WebhookLog = lazy(() => import('../features/record/WebhookLog'));
const Reference = lazy(() => import('../features/developer/Reference'));
const Columns = lazy(() => import('../features/developer/Columns'));

const CONTAINER_WIDTH = {
  sm: 'max-w-[56rem]',
  md: 'max-w-[72rem]',
  lg: 'max-w-[96rem]',
  full: 'max-w-none',
};

// Routes under `/admin`: nothing (the dashboard, if any), {resource}, {resource}/new,
// {resource}/{id}[/edit], and _pages/{key} for the app's own pages.
// `new` may be followed by `?{key}={id}&from={resource}`, to start a related record,
// by `?v.{key}={value}` to fill fields in,
// and a list by what it's showing (see `listUrl.ts`).
export default function App() {
  const [loggedIn, setLoggedIn] = useState(() => session.get() !== null);
  const [notice, setNotice] = useState('');
  const [meta, setMeta] = useState<Meta>();
  const [path, setPath] = useState(readRoute);
  // Counts navigations: a list rewrites its own address without one.
  const [visit, setVisit] = useState(0);
  const [error, setError] = useState('');
  // What an action said before sending the user here.
  const [said, setSaid] = useState<NoticeContent>('');
  const [ready, setReady] = useState(false);
  const [hostAuth, setHostAuth] = useState<Locale['auth']>();
  const [tenantEnabled, setTenantEnabled] = useState(false);
  const [tenant, setTenant] = useState<{ selected: string; options: TenantChoice[] }>();
  const [noTenants, setNoTenants] = useState(false);
  // The second step of signing in, when the server asks for it, and how many times it was given.
  const [mfa, setMfa] = useState<'verify' | 'setup'>();
  const [mfaGiven, setMfaGiven] = useState(0);
  // Whether it is being set up from the menu rather than asked for.
  const [settingUp, setSettingUp] = useState(false);
  // Whether the menu is showing on a narrow screen.
  const [menu, setMenu] = useState(false);
  // Whether the sidebar shows only its icons, on a wide one.
  const [narrow, setNarrow] = useState(() => recall('sidebar') === 'narrow');
  const menuId = useId();
  const content = useRef<HTMLElement>(null);
  const [halt, setHalt] = useState<Halt>();
  // Set at once, and kept when the dialog is closed to stay: further 401s say nothing new.
  const halted = useRef(false);
  // Another tab changed who this one would act as.
  const [moved, setMoved] = useState(false);
  // For callbacks that pages keep from their first render.
  const hasMeta = useRef(false);
  hasMeta.current = !!meta;

  useEffect(() => {
    const changed = (event: StorageEvent) => {
      if (session.holdsToken(event.key)) setMoved(session.moved());
    };
    window.addEventListener('storage', changed);
    return () => window.removeEventListener('storage', changed);
  }, []);

  useEffect(() => {
    request<Locale>(apiPath('locale'))
      .then((next) => {
        setAppearance(next.appearance);
        setLocale(next);
        if (next.auth) {
          session.useHost();
          setHostAuth(next.auth);
          setLoggedIn(true);
        }
        setTenantEnabled(next.tenancy === true);
        setReady(true);
      })
      .catch((e) => setError(e.message));
  }, []);

  useEffect(() => {
    const onChange = () => {
      canonicalizeResourcePath();
      setPath(readRoute());
      setVisit((v) => v + 1);
      setError('');
      setSaid(takeMessage());
      setMenu(false);
    };
    window.addEventListener(NAVIGATED, onChange);
    return () => window.removeEventListener(NAVIGATED, onChange);
  }, []);

  const logout = (reason = '') => {
    halted.current = false;
    setHalt(undefined);
    setMoved(false);
    session.clear();
    forgetTrails();
    setResourceClusters();
    setNotice(reason);
    setMfa(undefined);
    setSettingUp(false);
    setMeta(undefined);
    setTenant(undefined);
    setNoTenants(false);
    setLoggedIn(false);
  };

  const signOut = () => void flush().then(endSession);

  const endSession = () => {
    if (!hostAuth) {
      logout();
      return;
    }
    setError('');
    void endHostSession(hostAuth.logout)
      .then(() => logout())
      .catch((failure) => {
        if (failure instanceof ApiError && failure.status === 401) logout(t('login.expired'));
        else setError(t('login.host_sign_out_failed'));
      });
  };

  /** The server no longer takes this session. */
  const expired = () => {
    if (halted.current) return;
    if (session.impersonating()) {
      // Back to the admin's own session; writes from this page stay blocked.
      session.endImpersonation();
      halted.current = true;
      setHalt('ended');
    } else if (session.moved()) {
      // Another tab signed out or stopped impersonating: the notice says so.
      setMoved(true);
    } else if (hasMeta.current) {
      halted.current = true;
      setHalt(hostSession ? 'host' : 'signin');
    } else {
      logout(t('login.expired'));
    }
  };

  const onError = (e: unknown) => {
    if (e instanceof ApiError && e.status === 401) expired();
    else setError((e as Error).message);
  };

  useEffect(() => {
    if (!ready || !loggedIn) return;
    let active = true;
    async function load() {
      if (tenantEnabled) {
        const { tenants } = await request<{ tenants: TenantChoice[] }>(apiPath('tenants'));
        if (!active) return;
        const { selected, replaced } = bindTenant(tenants);
        if (!selected) {
          setNoTenants(true);
          return;
        }
        if (replaced && (location.pathname !== href() || location.search)) {
          location.replace(href());
          return;
        }
        setTenant({ selected: selected.key, options: tenants });
      }
      const loaded = await request<Meta>(apiPath('meta'));
      if (!active) return;
      setNoticeTimeout(loaded.notice_timeout);
      setRealtime(!!loaded.realtime);
      setDisplay(loaded.display);
      setColumnsOwner(loaded.user);
      setResourceClusters(loaded.clusters);
      canonicalizeResourcePath();
      setPath(readRoute());
      session.pin();
      setMoved(false);
      setMeta(loaded);
    }
    void load().catch((e) => {
      if (!active) return;
      // Not allowed into the panel at all. Elsewhere a 403 is about one
      // action, and the user stays signed in.
      if (hostAuth && !session.impersonating() && e instanceof ApiError && e.status === 401) logout();
      else if (e instanceof ApiError && e.status === 403 && e.mfa) setMfa(e.mfa);
      else if (e instanceof ApiError && e.status === 403) logout(e.message);
      else onError(e);
    });
    return () => { active = false; };
  }, [ready, loggedIn, tenantEnabled, mfaGiven, hostAuth]);

  if (!ready) return <p className="p-6 text-slate-500">{error}</p>;
  if (!loggedIn) return <Login notice={notice} hostLogin={hostAuth?.login} onLogin={() => setLoggedIn(true)} />;
  if (mfa) {
    return <Mfa step={mfa} leaveLabel={t('actions.sign_out')} leaveError={error} onLeave={signOut} onDone={() => { setMfa(undefined); setMfaGiven((n) => n + 1); }} />;
  }
  if (settingUp) {
    return <Mfa step="setup" leaveLabel={t('actions.cancel')} onLeave={() => setSettingUp(false)} onDone={() => { setSettingUp(false); setMfaGiven((n) => n + 1); }} />;
  }
  if (noTenants) return (
    <main className="space-y-3 p-6">
      <p role="status">{t('app.no_tenants')}</p>
      {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
      <button type="button" className="btn" onClick={signOut}>{t('actions.sign_out')}</button>
    </main>
  );
  const overlay = halt && (
    <SessionOverlay
      halt={halt}
      canStay={!!meta}
      user={meta?.user ?? null}
      hostLogin={hostAuth?.login}
      onResume={() => {
        halted.current = false;
        setHalt(undefined);
        setMoved(false);
        setError('');
        window.dispatchEvent(new Event(SIGNED_IN_AGAIN));
        // A page that never loaded has nothing typed to keep: ask for it again.
        if (!content.current?.querySelector('form:not([data-filters]), dialog[open], tbody input:checked')) setVisit((v) => v + 1);
      }}
      onStay={() => {
        // The sign-in can be asked for again; an ended impersonation can't be undone.
        if (halt === 'host') halted.current = false;
        else setMoved(true);
        setHalt(undefined);
      }}
      onSignOut={() => { release(); signOut(); }}
    />
  );
  if (!meta) return <><p className="p-6 text-slate-500">{error || t('app.loading')}</p>{overlay}</>;

  const at = place(path.parts, meta);
  const resource = 'name' in at ? meta.resources.find((r) => r.name === at.name) : undefined;
  const embedded = inEmbed();

  const [segment, prefix, member] = path.parts.filter(Boolean);
  const cluster = resource && meta.clusters?.find((entry) => segment === '_clusters'
    ? clusterPath(entry.key) === `_clusters/${prefix}`
    : entry.resources.includes(resource.name));
  const activeMember = segment === '_clusters' ? member ?? cluster?.resources[0] : resource?.name;
  const clusterNav = cluster && (
    <nav aria-label={t('app.cluster_navigation', { cluster: cluster.label })} className="mb-4 flex flex-wrap gap-1 border-b border-slate-200 pb-2 print:hidden">
      {cluster.resources.map((name) => {
        const item = meta.resources.find((candidate) => candidate.name === name);
        return item && (
          <a key={name} href={href(name)} aria-current={name === activeMember ? 'page' : undefined}
            className="rounded-md px-3 py-1.5 text-sm font-medium text-slate-600 hover:bg-slate-100 aria-[current=page]:bg-brand-50 aria-[current=page]:text-brand-700">
            {item.label}
          </a>
        );
      })}
    </nav>
  );

  const attachment = resource && meta.assistant?.resources.includes(resource.name)
    && (at.page === 'show' || (at.page === 'list' && new URLSearchParams(path.query).get('trashed') !== '1'))
    ? { resource: resource.name, label: resource.label, id: at.page === 'show' ? at.id : undefined }
    : undefined;

  const page = () => {
    if (at.page === 'dashboard') return <><Crumbs current={t('app.dashboard')} /><Dashboard resources={meta.resources} onError={onError} /></>;
    if (at.page === 'board') {
      const board = meta.dashboards?.find((item) => item.key === at.key);
      if (!board) return <NotFoundPage />;
      return <><Crumbs current={board.label} /><Dashboard key={board.key} resources={meta.resources} onError={onError} onDone={setSaid} title={board.label} description={board.description} cardsPath={apiPath(`dashboards/${encodeURIComponent(board.key)}`)} /></>;
    }
    if (at.page === 'status') return <StatusPage onError={onError} />;
    if (at.page === 'roles') return <Roles onError={onError} />;
    if (at.page === 'history') return <><Crumbs current={t('audit.title')} /><AuditLog resources={meta.resources} onError={onError} /></>;
    if (at.page === 'webhooks') return <><Crumbs current={t('webhooks.title')} /><Suspense fallback={<div className="card p-4"><Skeleton lines={6} /></div>}><WebhookLog resources={meta.resources} onError={onError} /></Suspense></>;
    if (at.page === 'reference') return <Suspense fallback={<div className="card p-4"><Skeleton lines={6} /></div>}><Reference onError={onError} /></Suspense>;
    if (at.page === 'columns') return <Suspense fallback={<div className="card p-4"><Skeleton lines={6} /></div>}><Columns onError={onError} /></Suspense>;
    if (at.page === 'custom') {
      const own = meta.pages.find((p) => p.key === at.key)!;
      return <CustomPage key={`${own.key}/${visit}`} page={own} pages={meta.pages} query={path.query} onError={onError} />;
    }
    if (at.page === 'empty') return <><Crumbs current={t('breadcrumb.home')} /><p>{t('app.no_resources')}</p></>;
    if (at.page === 'not_found' || !resource) return <NotFoundPage />;
    // `key` gives each page fresh state when the URL changes.
    const key = `${resource.name}/${visit}`;
    const props = { resource, onError };
    const recordProps = { resources: meta.resources, query: path.query };
    if (at.page === 'new') return <Form key={key} {...props} {...recordProps} start={new URLSearchParams(path.query)} />;
    if (at.page === 'single') return <Single key={key} {...props} {...recordProps} />;
    if (at.page === 'edit') return <Form key={key} {...props} {...recordProps} id={at.id} parentRecord={at.parent} />;
    if (at.page === 'show') return <Show key={key} {...props} {...recordProps} id={at.id} parentRecord={at.parent} />;
    if (at.page === 'action') return <LinkedAction key={key} {...props} actionKey={at.key} query={path.query} />;
    return <><Crumbs current={resource.label} /><List key={key} {...props} resources={meta.resources} /></>;
  };

  // The menu entry for this page, if it has one.
  const current =
    at.page === 'dashboard' ? href() : at.page === 'board' ? href(`_dashboards/${at.key}`) : at.page === 'custom' ? href(`_pages/${at.key}`) : at.page === 'roles' ? href('_roles') : at.page === 'status' ? href('status') : at.page === 'history' ? href('_history') : at.page === 'webhooks' ? href('_webhooks') : at.page === 'reference' ? href('_developer') : at.page === 'columns' ? href('_developer/columns') : cluster ? href(clusterPath(cluster.key)) : resource ? href(resource.name) : '';

  return (
    <HotkeySettings.Provider value={meta.hotkeys}>
    <div className="min-h-screen md:flex print:block print:min-h-0">
      {!embedded && <Sidebar meta={meta} current={current} narrow={narrow} menuId={menuId} open={menu} onOpen={setMenu} onError={onError} onDone={setSaid} />}
      <main ref={content} tabIndex={-1} aria-label={embedded ? t('embed.title') : undefined} className="min-w-0 flex-1 p-4 focus:outline-none md:px-6 md:py-4 print:p-0">
        <div className={`mx-auto ${CONTAINER_WIDTH[meta.layout.container_width]} print:max-w-none`}>
          {!embedded && <header data-app-header className="mb-3 flex flex-wrap items-center justify-end gap-x-4 gap-y-2 md:sticky md:top-0 md:z-20 md:-mx-6 md:-mt-4 md:border-b md:border-slate-200 md:bg-slate-50 md:px-6 md:py-3 print:hidden">
            <div className="me-auto flex min-w-0 items-center gap-2">
              <Tip text={narrow ? t('app.expand') : t('app.collapse')} className="inline-flex shrink-0 max-md:hidden">
                <button type="button" className="btn-icon" aria-label={narrow ? t('app.expand') : t('app.collapse')}
                  aria-pressed={narrow} aria-controls={menuId}
                  onClick={() => {
                    remember('sidebar', narrow ? 'wide' : 'narrow');
                    setNarrow(!narrow);
                  }}>
                  <Icon name="sidebar" />
                </button>
              </Tip>
              {meta.search && <GlobalSearch onError={onError} />}
            </div>
            {tenant && (
              <label className="flex min-w-0 flex-wrap items-center gap-2 text-sm">
                <span>{t('app.tenant')}</span>
                <select
                  className="min-w-0 max-w-full rounded border border-slate-300 bg-white px-2 py-1"
                  value={tenant.selected}
                  onChange={(event) => {
                    if (!mayLeave()) return;
                    rememberTenant(event.target.value);
                    forgetTrails();
                    location.assign(href());
                  }}
                >
                  {tenant.options.map(({ key, label }) => <option key={key} value={key}>{label}</option>)}
                </select>
              </label>
            )}
            {meta.header && meta.header.length > 0 && (
              <div className="flex min-w-0 flex-wrap items-center justify-end gap-x-3 gap-y-1">
                {meta.header.map((item) => (
                  <a key={item.href} href={item.href} className="text-sm font-medium text-slate-600 hover:text-slate-900"
                    target={item.external ? '_blank' : undefined} rel={item.external ? 'noopener noreferrer' : undefined}
                    aria-description={item.external ? t('values.opens_new_tab') : undefined}>
                    {item.label}{item.external && <span aria-hidden="true"> ↗</span>}
                    <KeyHint menu={item.hotkey} className="text-slate-500" />
                  </a>
                ))}
              </div>
            )}
            <HotkeyPanel menu={shortcutsOf(meta)} />
            {meta.notifications && <Notifications />}
            {meta.assistant && <Assistant key={visit} attachment={attachment} onError={onError} />}
            <ThemeSwitcher />
            <UserMenu
              user={meta.user}
              avatar={meta.user_avatar}
              staffRole={meta.staff_role}
              links={meta.profile}
              onTwoStep={meta.mfa && !meta.mfa.enabled ? () => setSettingUp(true) : undefined}
              onSignOut={() => { if (mayLeave()) signOut(); }}
            />
          </header>}
          {moved && (
            <div role="alert" className="sticky top-0 z-50 mb-4 flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
              <span>{t('session.changed')}</span>
              <button type="button" className="btn" onClick={() => location.reload()}>{t('session.reload')}</button>
            </div>
          )}
          {meta.impersonating && (
            <p role="status" className="mb-4 flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
              <span>{t('impersonate.banner', { name: meta.impersonating.name })}</span>
              <button type="button" className="btn" onClick={() => {
                // The page is about to be replaced: a 401 on the way says nothing.
                void flush().then(() => {
                  halted.current = true;
                  return request(apiPath('impersonate/stop'), 'POST');
                })
                  .catch(() => {})
                  .finally(() => {
                    // Another tab may have stopped it: then the token is the admin's own.
                    if (session.impersonating()) session.endImpersonation();
                    location.assign(href());
                  });
              }}>{t('impersonate.stop')}</button>
            </p>
          )}
          {error && (
            <p role="alert" className="mb-4 rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700">
              {error}
            </p>
          )}
          <Notice key={visit} message={said} />
          <UndoToasts />
          <JobsPanel onError={onError} />
          <Callouts all={meta?.callouts ?? []} scope="*" />
          {clusterNav}
          <BreadcrumbStart.Provider value={meta.breadcrumbs ?? null}>{page()}</BreadcrumbStart.Provider>
        </div>
      </main>
      {!embedded && meta.layout.back_to_top !== null && <BackToTop threshold={meta.layout.back_to_top} target={content} />}
      {overlay}
    </div>
    </HotkeySettings.Provider>
  );
}
