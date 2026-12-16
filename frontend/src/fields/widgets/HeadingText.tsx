import type { Field } from '../../api/api';

export function HeadingText({ field }: { field: Field }) {
  // The server sanitizes configured and translated HTML before publishing metadata.
  return field.heading_html
    ? <div dangerouslySetInnerHTML={{ __html: field.heading_html }} />
    : field.label;
}
