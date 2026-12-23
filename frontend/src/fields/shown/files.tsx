import Attachment from '../widgets/Attachment';
import type { Show } from './types';

export const file: Show = ({ field, row, value, recordUrl, large, interactive }) => (
  <Attachment position={field.focal_point ? String(row[field.focal_point] ?? '') || undefined : undefined} url={`${recordUrl}/files/${field.key}`} path={String(value)} large={large} interactive={interactive} locked={field.denied_files?.includes('download')} />
);

export const files: Show = ({ field, value, recordUrl, large, interactive }) => {
  if (!Array.isArray(value)) return <>{String(value)}</>;
  return (
    <span className="flex flex-wrap items-center gap-2">
      {value.map(String).map((path) => (
        <Attachment key={path} url={`${recordUrl}/files/${field.key}?${new URLSearchParams({ path })}`} path={path} large={large} interactive={interactive} locked={field.denied_files?.includes('download')} />
      ))}
    </span>
  );
};
