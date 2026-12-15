import { useState } from 'react';
import Dialog from './Dialog';

type Question = {
  /** The dialog's heading, and what the button that goes ahead is called. */
  label: string;
  text: string;
  /** The button that goes ahead is red. */
  danger?: boolean;
  onYes: () => void;
};

/** "Are you sure?" as one of the panel's own dialogs: render `dialog`, call `ask`. */
export default function useConfirm() {
  const [asked, setAsked] = useState<Question>();
  const dialog = asked && (
    <Dialog
      title={asked.label}
      submit={asked.label}
      submitDisabled={false}
      danger={asked.danger}
      onSubmit={() => {
        setAsked(undefined);
        asked.onYes();
      }}
      onCancel={() => setAsked(undefined)}
    >
      <p>{asked.text}</p>
    </Dialog>
  );
  return { dialog, ask: setAsked };
}
