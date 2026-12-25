import { useEffect, useRef, useState } from 'react';
import { ApiError, request } from '../../api/api';
import Dialog from '../../components/Dialog';
import { t } from '../../lib/i18n';
import { apiPath } from '../../lib/panelPath';

export type Attachment = { resource: string; label: string; id?: string };
type Message = { role: 'user' | 'assistant'; text: string };

export default function Assistant({ attachment, onError }: { attachment?: Attachment; onError: (error: unknown) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="btn" onClick={() => setOpen(true)}>{t('assistant.title')}</button>
      {open && <Conversation attachment={attachment} onClose={() => setOpen(false)} onError={onError} />}
    </>
  );
}

function Conversation({ attachment, onClose, onError }: { attachment?: Attachment; onClose: () => void; onError: (error: unknown) => void }) {
  const [thread, setThread] = useState<Message[]>([]);
  const [draft, setDraft] = useState('');
  const [attach, setAttach] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const pending = useRef<AbortController | null>(null);
  const transcript = useRef<HTMLOListElement>(null);

  useEffect(() => () => pending.current?.abort(), []);
  useEffect(() => {
    if (transcript.current) transcript.current.scrollTop = transcript.current.scrollHeight;
  }, [thread]);

  async function submit() {
    const text = draft.trim();
    if (!text || pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    setBusy(true);
    setError('');
    const messages: Message[] = [...thread.slice(-8), { role: 'user', text }];
    try {
      const { answer } = await request<{ answer: string }>(apiPath('assistant'), 'POST', {
        messages,
        attachment: attach && attachment ? { resource: attachment.resource, id: attachment.id } : undefined,
      }, { signal: controller.signal });
      if (controller.signal.aborted) return;
      setThread([...messages, { role: 'assistant', text: answer }]);
      setDraft('');
    } catch (failure) {
      if (controller.signal.aborted) return;
      if (failure instanceof ApiError && failure.status === 401) onError(failure);
      else setError(failure instanceof ApiError ? failure.message : t('assistant.unavailable'));
    } finally {
      if (!controller.signal.aborted) {
        pending.current = null;
        setBusy(false);
      }
    }
  }

  return (
    <Dialog title={t('assistant.title')} submit={t('assistant.send')} submitDisabled={busy || !draft.trim()}
      onSubmit={() => void submit()} onCancel={onClose}
      onOpen={(dialog) => dialog.querySelector('textarea')?.focus()}>
      <p className="text-sm text-slate-600">{t('assistant.disclosure')}</p>
      <ol ref={transcript} role="log" aria-label={t('assistant.conversation')}
        className={thread.length ? 'max-h-[32vh] space-y-3 overflow-y-auto rounded-lg border border-slate-200 p-3' : 'sr-only'}>
        {thread.map((message, index) => (
          <li key={index} className={message.role === 'user' ? 'rounded-md bg-slate-100 p-2.5' : 'p-2.5'}>
            <p className="mb-1 text-xs font-semibold text-slate-600">{t(`assistant.role_${message.role}`)}</p>
            <p className="whitespace-pre-wrap break-words">{message.text}</p>
          </li>
        ))}
      </ol>
      <label className="block space-y-1.5">
        <span className="font-medium">{t('assistant.question')}</span>
        <textarea className="input w-full resize-y" rows={3} maxLength={2000} value={draft}
          readOnly={busy} onChange={(event) => setDraft(event.target.value)} />
      </label>
      {attachment && (
        <label className="flex items-start gap-2 text-sm">
          <input type="checkbox" className="mt-0.5" checked={attach} disabled={busy} onChange={(event) => setAttach(event.target.checked)} />
          <span>{t(attachment.id ? 'assistant.attach_record' : 'assistant.attach_list', { resource: attachment.label })}</span>
        </label>
      )}
      {busy && <p role="status" className="text-slate-600">{t('assistant.waiting')}</p>}
      {error && <p role="alert" className="text-red-700">{error}</p>}
    </Dialog>
  );
}
