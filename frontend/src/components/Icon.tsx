const paths = {
  search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14ZM20 20l-4-4',
  plus: 'M12 5v14M5 12h14',
  trash: 'M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3',
  download: 'M12 4v11M8 11l4 4 4-4M5 20h14',
  more: 'M6 12h.01M12 12h.01M18 12h.01',
  logout: 'M14 4h5v16h-5M4 12h11M11 8l4 4-4 4',
};

/** A small line drawing, in the colour of the text beside it. */
export default function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={name === 'more' ? 3 : 1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      className="size-4 shrink-0"
    >
      <path d={paths[name]} />
    </svg>
  );
}
