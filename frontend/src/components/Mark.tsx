/** The panel's initial on a tile, standing in for a logo. */
export default function Mark({ title }: { title: string }) {
  return (
    <span aria-hidden="true" className="grid size-7 shrink-0 place-items-center rounded-md bg-brand-600 text-sm font-bold text-white">
      {[...title][0]?.toUpperCase()}
    </span>
  );
}
