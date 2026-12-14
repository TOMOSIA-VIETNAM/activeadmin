/** Why a field was refused, if it was. */
export default function FieldError({ message }: { message?: string }) {
  if (!message) return null;
  return <p role="alert" className="field-error mt-1 text-sm text-red-600">{message}</p>;
}
