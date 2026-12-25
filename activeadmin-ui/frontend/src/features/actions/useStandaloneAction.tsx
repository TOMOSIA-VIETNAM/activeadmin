import type { NoticeContent, Resource } from '../../api/api';
import useActionFlow from './useActionFlow';

/**
 * Runs actions that need no record, asking first if the action does. Render
 * `form` wherever `choose` is offered.
 */
export default function useStandaloneAction(
  resources: Resource[],
  onError: (error: unknown) => void,
  onDone: (message: NoticeContent) => void,
  onRan?: () => void,
) {
  const { choose: openAction, running, form } = useActionFlow(onError, onDone, onRan);
  const choose = (resourceName: string, key: string) => {
    const resource = resources.find((other) => other.name === resourceName);
    const action = resource?.actions.find((other) => other.key === key && other.standalone && !other.association);
    if (resource && action) openAction({ resource, action, ids: [], count: 0 });
  };
  return { choose, running, form };
}
