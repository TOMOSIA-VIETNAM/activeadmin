// With a Content Security Policy, the server puts a nonce in the page, which a
// `<style>` the page adds has to carry (`ActiveAdmin::csp`). The same `<meta>` is
// where Trix looks for it.

/** This page's nonce, or empty where no policy was set. */
export function cspNonce(): string {
  return document.querySelector<HTMLMetaElement>('meta[name="csp-nonce"]')?.content ?? '';
}
