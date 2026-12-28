import { useEffect, useRef } from 'react';

/**
 * A file input is off while its file is cropped and sent, so it loses the
 * keyboard. Give it back once `busy` ends, for an input that opens the editor.
 */
export function useFocusBack(wanted: boolean | undefined, busy: boolean) {
  const input = useRef<HTMLInputElement>(null);
  const was = useRef(false);
  useEffect(() => {
    if (wanted && was.current && !busy) input.current?.focus();
    was.current = busy;
  }, [wanted, busy]);
  return input;
}
