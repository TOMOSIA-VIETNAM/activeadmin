import { useState } from 'react';
import { endpoint, request, type ActionDone, type CustomAction, type NoticeContent, type Resource, saveSent } from '../../api/api';
import { follow as open } from '../../app/route';
import { follow as watchJob } from '../../lib/jobs';
import ActionForm from './ActionForm';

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
  const [asking, setAsking] = useState<{ resource: Resource; action: CustomAction }>();
  const [running, setRunning] = useState(false);
  const run = (resource: Resource, action: CustomAction, input: Record<string, unknown>, confirmation = '') => {
    setRunning(true);
    return request<ActionDone>(`${endpoint(resource)}/actions/${action.key}`, 'POST', { ids: [], input, confirmation })
      .then(({ message, feedback, redirect, download, job }) => {
        setAsking(undefined);
        if (job) watchJob(job);
        if (download) saveSent(download);
        const notice = feedback?.length ? feedback : message;
        onDone(notice);
        if (redirect) open(redirect, notice);
        else onRan?.();
      })
      .finally(() => setRunning(false));
  };
  const choose = (resourceName: string, key: string) => {
    const resource = resources.find((other) => other.name === resourceName);
    const action = resource?.actions.find((other) => other.key === key && other.standalone);
    if (!resource || !action) return;
    if (action.confirm || action.fields.length > 0) setAsking({ resource, action });
    else run(resource, action, {}).catch(onError);
  };
  const form = asking && (
    <ActionForm
      action={asking.action}
      count={0}
      running={running}
      onRun={(input, confirmation) => run(asking.resource, asking.action, input, confirmation)}
      onCancel={() => setAsking(undefined)}
      onError={onError}
    />
  );
  return { choose, running, form };
}
