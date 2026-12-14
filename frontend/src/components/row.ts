/** One line of the sidebar: an icon, then words; only the icon when narrow. */
export const sideRow = (narrow?: boolean) =>
  `flex min-h-8 pointer-coarse:min-h-10 w-full cursor-pointer items-center gap-2 rounded-md px-2.5 text-sm text-slate-700 hover:bg-slate-100 ${narrow ? 'md:justify-center md:px-0' : ''}`;
