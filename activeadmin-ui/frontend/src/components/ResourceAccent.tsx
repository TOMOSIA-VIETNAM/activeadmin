export default function ResourceAccent({ color }: { color: string }) {
  return (
    <span aria-hidden="true" className="inline-block size-2.5 shrink-0 rounded-full border border-slate-400 align-middle"
      style={{ backgroundColor: color }} />
  );
}
