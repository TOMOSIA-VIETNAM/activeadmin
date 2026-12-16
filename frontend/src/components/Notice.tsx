import { useEffect, useState } from 'react';
import { noticeTimeout } from '../lib/noticeTimeout';

/** What an action reported back. It goes by itself if the app set `notice_timeout`. */
export default function Notice({ message }: { message: string }) {
  const [gone, setGone] = useState(false);
  useEffect(() => {
    setGone(false);
    const ms = noticeTimeout();
    if (!message || ms === null) return;
    const timer = setTimeout(() => setGone(true), ms);
    return () => clearTimeout(timer);
  }, [message]);
  if (!message || gone) return null;
  return (
    <p role="status" className="mb-3 rounded-md border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800">
      {message}
    </p>
  );
}
