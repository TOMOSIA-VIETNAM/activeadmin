import { useEffect, useState } from 'react';
import { ApiError, request } from '../../api/api';

/** What `url` answers. A sign-in that has ended goes to `onError`. */
export function useLoaded<T>(url: string, onError: (error: unknown) => void) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState<Error>();
  useEffect(() => {
    let active = true;
    request<T>(url)
      .then((loaded) => { if (active) setData(loaded); })
      .catch((failure: Error) => {
        if (!active) return;
        if (failure instanceof ApiError && failure.status === 401) onError(failure);
        else setError(failure);
      });
    return () => { active = false; };
  }, [url]);
  return { data, error };
}
