import { useEffect, useState } from 'react';
import { noticeTimeout } from '../lib/noticeTimeout';
import type { ActionFeedback, NoticeContent } from '../api/api';
import { t } from '../lib/i18n';

const colors = {
  success: 'border-emerald-200 bg-emerald-50 text-emerald-800',
  info: 'border-sky-200 bg-sky-50 text-sky-800',
  warning: 'border-amber-200 bg-amber-50 text-amber-900',
  error: 'border-red-200 bg-red-50 text-red-800',
} satisfies Record<ActionFeedback['tone'], string>;

const box = 'rounded-md border px-3 py-2 text-sm wrap-anywhere';

export function FeedbackMessages({ feedback }: { feedback: ActionFeedback[] }) {
  return (
    <div className="space-y-2">
      {feedback.map(({tone, message}, index) => (
        <div key={index} role={tone === 'error' ? 'alert' : 'status'} className={`${box} ${colors[tone]}`}>
          <p className="font-semibold">{t(`action_feedback.${tone}`)}</p>
          <p>{message}</p>
        </div>
      ))}
    </div>
  );
}

/** What an action reported back. It goes by itself if the app set `notice_timeout`. */
export default function Notice({ message }: { message: NoticeContent }) {
  const [gone, setGone] = useState(false);
  useEffect(() => {
    setGone(false);
    const ms = noticeTimeout();
    if (!message || ms === null) return;
    const timer = setTimeout(() => setGone(true), ms);
    return () => clearTimeout(timer);
  }, [message]);
  if (!message.length || gone) return null;
  if (typeof message !== 'string') {
    return <div className="mb-3"><FeedbackMessages feedback={message} /></div>;
  }
  return (
    <p role="status" className={`mb-3 ${box} ${colors.success}`}>
      {message}
    </p>
  );
}
