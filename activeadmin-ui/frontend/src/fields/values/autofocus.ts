/** Focus the first declared input that the form currently shows and allows. */
export function focusField(form: HTMLElement | null) {
  if (!form) return;
  const controls = ':is(input:not([type="hidden"]),select,textarea):enabled';
  const targets = form.querySelectorAll<HTMLElement>(`[data-field-autofocus] ${controls}`);
  for (const target of targets) {
    if (!target.getClientRects().length || target.closest('[hidden]')) continue;
    target.focus();
    if (document.activeElement === target) return;
  }
}
