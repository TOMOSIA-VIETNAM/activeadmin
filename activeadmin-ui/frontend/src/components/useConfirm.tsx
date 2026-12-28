import { type ReactNode, useEffect, useState } from 'react';
import Dialog from './Dialog';

export type ConfirmDetails = {
  load: () => Promise<ReactNode>;
  loading: ReactNode;
  failed: ReactNode;
};

type Question = {
  /** The dialog's heading, also used on its submit button unless overridden. */
  label: string;
  submit?: string;
  text: string;
  details?: ConfirmDetails;
  /** The button that goes ahead is red. */
  danger?: boolean;
  onYes: () => void;
};

/** "Are you sure?" as one of the panel's own dialogs: render `dialog`, call `ask`. */
export default function useConfirm() {
  const [asked, setAsked] = useState<Question>();
  const dialog = asked && <Confirmation asked={asked} close={() => setAsked(undefined)} />;
  return { dialog, ask: setAsked };
}

function Confirmation({ asked, close }: { asked: Question; close: () => void }) {
  const details = asked.details;
  const [loaded, setLoaded] = useState<{ source: ConfirmDetails; content: ReactNode }>();
  useEffect(() => {
    if (!details) return;
    let current = true;
    const show = (content: ReactNode) => {
      if (current) setLoaded({ source: details, content });
    };
    details.load().then(show, () => show(details.failed));
    return () => { current = false; };
  }, [details]);
  const waiting = !!details && loaded?.source !== details;
  return (
    <Dialog
      title={asked.label}
      submit={asked.submit ?? asked.label}
      submitDisabled={waiting}
      danger={asked.danger}
      onSubmit={() => {
        if (waiting) return;
        close();
        asked.onYes();
      }}
      onCancel={close}
    >
      <p>{asked.text}</p>
      {details && (waiting ? details.loading : loaded?.content)}
    </Dialog>
  );
}
