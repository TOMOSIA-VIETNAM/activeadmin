/** The way back up: the resource's list, above the heading. */
export default function Crumbs({ href, label }: { href: string; label: string }) {
  return (
    <nav className="mb-0.5 text-sm">
      <a href={href} className="text-slate-500 hover:text-brand-600 hover:underline">{label}</a>
      <span aria-hidden="true" className="ml-1.5 text-slate-300">/</span>
    </nav>
  );
}
