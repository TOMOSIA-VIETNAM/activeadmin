import { useState } from 'react';
import Dialog from './Dialog';

type Question = {
  /** The dialog's heading, also used on its submit button unless overridden. */
  label: string;
  submit?: string;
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
      submit={asked.submit ?? asked.label}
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
