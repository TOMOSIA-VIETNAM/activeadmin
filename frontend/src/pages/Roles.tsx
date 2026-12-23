import { apiPath } from '../lib/panelPath';
import { useEffect, useState } from 'react';
import { request } from '../api/api';
import Crumbs from '../components/Crumbs';
import PageTitle from '../components/PageTitle';
import Skeleton from '../components/Skeleton';
import { ACTIONS, type Permissions, parseMembers, setAction, setField } from '../lib/roles';
import { t } from '../lib/i18n';

type Role = { id?: number | string; name: string; superadmin: boolean; permissions: Permissions; members: string[] };
type Matrix = { roles: Required<Role>[]; resources: { name: string; label: string; fields: { key: string; label: string }[] }[]; open: boolean };

const blank = (): Role => ({ name: '', superadmin: false, permissions: {}, members: [] });

/** The roles, each with who is in it and what it may do with every resource and field. */
export default function Roles({ onError }: { onError: (e: unknown) => void }) {
  const [matrix, setMatrix] = useState<Matrix>();
  const [role, setRole] = useState<Role>();
  const [members, setMembers] = useState('');
  const [opened, setOpened] = useState<string>();
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [sure, setSure] = useState(false);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = () =>
    request<Matrix>(apiPath('roles'))
      .then(setMatrix)
      .catch(onError);
  useEffect(() => void load(), []);

  const choose = (next: Role) => {
    setRole(next);
    setMembers(next.members.join('\n'));
    setErrors({});
    setSure(false);
    setSaved(false);
  };

  const save = () => {
    if (!role || busy) return;
    const body = { ...role, members: parseMembers(members) };
    const call = role.id === undefined ? request<{ id: number | string }>(apiPath('roles'), 'POST', body) : request(apiPath(`roles/${role.id}`), 'PUT', body);
    setErrors({});
    setSaved(false);
    setBusy(true);
    call
      .then(async (done) => {
        await load();
        const id = role.id ?? (done as { id: number | string }).id;
        setRole({ ...body, id });
        setSaved(true);
      })
      .catch((e) => (e.fields && Object.keys(e.fields).length ? setErrors(e.fields) : onError(e)))
      .finally(() => setBusy(false));
  };

  const remove = () => {
    if (role?.id === undefined || busy) return;
    setBusy(true);
    request(apiPath(`roles/${role.id}`), 'DELETE')
      .then(async () => {
        setRole(undefined);
        await load();
      })
      .catch((e) => {
        setSure(false);
        if (e.fields && Object.keys(e.fields).length) setErrors(e.fields);
        else onError(e);
      })
      .finally(() => setBusy(false));
  };

  if (!matrix) return <div className="card p-4 md:w-56"><Skeleton /></div>;
  const cell = 'px-2 py-1 text-center';

  return (
    <>
      <Crumbs current={t('roles.title')} />
      <PageTitle text={t('roles.title')} />
      <h1 className="mb-3 text-xl font-semibold">{t('roles.title')}</h1>
      {matrix.open && <p role="note" className="mb-3 rounded-md bg-amber-50 p-3 text-sm text-amber-900">{t('roles.open')}</p>}
      <div className="flex flex-col gap-6 md:flex-row">
        <div className="card flex shrink-0 flex-col gap-1 p-2 md:w-56 md:self-start">
          {matrix.roles.map((r) => (
            <button
              key={r.id}
              type="button"
              disabled={busy}
              aria-current={role?.id === r.id ? 'true' : undefined}
              className="cursor-pointer truncate rounded-md px-2.5 py-1.5 text-start text-sm hover:bg-slate-100 aria-[current=true]:bg-brand-50 aria-[current=true]:font-semibold"
              onClick={() => choose(r)}
            >
              {r.name}
              {r.superadmin && <span className="ms-1 text-xs text-slate-500">★</span>}
            </button>
          ))}
          <button type="button" className="btn mt-2" disabled={busy} onClick={() => choose(blank())}>
            {t('roles.new')}
          </button>
        </div>
        {!role && <p className="text-sm text-slate-500 md:self-center">{t('roles.choose')}</p>}
        {role && (
          <form
            inert={busy}
            className="card min-w-0 flex-1 space-y-4 p-4"
            onSubmit={(e) => {
              e.preventDefault();
              save();
            }}
          >
            <label className="block text-sm font-medium">
              {t('roles.name')}
              <input className="input mt-1" value={role.name} onChange={(e) => setRole({ ...role, name: e.target.value })} />
              {errors.name && <span role="alert" className="text-sm text-red-600">{errors.name}</span>}
            </label>
            <label className="flex items-center gap-2 text-sm">
              <input type="checkbox" className="checkbox" checked={role.superadmin} onChange={(e) => setRole({ ...role, superadmin: e.target.checked })} />
              {t('roles.superadmin')}
            </label>
            {errors.superadmin && <p role="alert" className="text-sm text-red-600">{errors.superadmin}</p>}
            <label className="block text-sm font-medium">
              {t('roles.members')}
              <textarea className="input mt-1 font-mono" rows={3} value={members} onChange={(e) => setMembers(e.target.value)} />
              <span className="text-xs font-normal text-slate-500">{t('roles.members_help')}</span>
            </label>
            {role.superadmin ? (
              <p className="text-sm text-slate-600">{t('roles.superadmin_all')}</p>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-sm">
                  <thead>
                    <tr className="text-start text-slate-500">
                      <th className="px-2 py-1 font-medium">{t('roles.resource')}</th>
                      {ACTIONS.map((a) => (
                        <th key={a} className={`${cell} font-medium`}>{t(`roles.${a}`)}</th>
                      ))}
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {matrix.resources.map((r) => {
                      const grant = role.permissions[r.name];
                      return [
                        <tr key={r.name} className="border-t border-slate-100">
                          <td className="px-2 py-1 font-medium">{r.label}</td>
                          {ACTIONS.map((a) => (
                            <td key={a} className={cell}>
                              <input
                                type="checkbox"
                                className="checkbox"
                                aria-label={`${r.label}: ${t(`roles.${a}`)}`}
                                checked={grant?.actions.includes(a) ?? false}
                                onChange={(e) => setRole({ ...role, permissions: setAction(role.permissions, r.name, a, e.target.checked) })}
                              />
                            </td>
                          ))}
                          <td className="px-2 py-1 text-end">
                            {grant && (
                              <button type="button" className="cursor-pointer text-xs text-brand-600 hover:underline" aria-expanded={opened === r.name} onClick={() => setOpened(opened === r.name ? undefined : r.name)}>
                                {t('roles.fields')}
                              </button>
                            )}
                          </td>
                        </tr>,
                        grant && opened === r.name && (
                          <tr key={`${r.name}:fields`} className="bg-slate-50">
                            <td colSpan={6} className="px-4 py-2">
                              <table className="text-sm">
                                <thead>
                                  <tr className="text-start text-xs text-slate-500">
                                    <th className="pe-6 font-medium">{t('roles.field')}</th>
                                    <th className="pe-4 font-medium">{t('roles.hide')}</th>
                                    <th className="font-medium">{t('roles.readonly')}</th>
                                  </tr>
                                </thead>
                                <tbody>
                                  {r.fields.map((f) => (
                                    <tr key={f.key}>
                                      <td className="pe-6">{f.label}</td>
                                      {(['hidden', 'readonly'] as const).map((kind) => (
                                        <td key={kind} className="pe-4">
                                          <input
                                            type="checkbox"
                                            className="checkbox"
                                            aria-label={`${f.label}: ${t(kind === 'hidden' ? 'roles.hide' : 'roles.readonly')}`}
                                            checked={grant[kind].includes(f.key)}
                                            onChange={(e) => setRole({ ...role, permissions: setField(role.permissions, r.name, kind, f.key, e.target.checked) })}
                                          />
                                        </td>
                                      ))}
                                    </tr>
                                  ))}
                                </tbody>
                              </table>
                            </td>
                          </tr>
                        ),
                      ];
                    })}
                  </tbody>
                </table>
              </div>
            )}
            <div className="flex items-center gap-2">
              <button type="submit" className="btn-primary" disabled={busy}>{t('roles.save')}</button>
              {role.id !== undefined &&
                (sure ? (
                  <button type="button" className="btn-danger" disabled={busy} onClick={remove}>{t('roles.delete_sure')}</button>
                ) : (
                  <button type="button" className="btn" onClick={() => setSure(true)}>{t('roles.delete')}</button>
                ))}
              {saved && <span role="status" className="text-sm text-slate-500">{t('roles.saved')}</span>}
            </div>
          </form>
        )}
      </div>
    </>
  );
}
