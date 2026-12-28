import { useState } from 'react';
import { ApiError, type ActionDone, type ActionParent, type CustomAction, endpoint, type Id, type NoticeContent, request, type Resource, saveSent } from '../../api/api';
import { follow as open } from '../../app/route';
import { follow as watchJob } from '../../lib/jobs';
import ActionForm from './ActionForm';

export type ActionFiles = Record<string, File>;

type Step = {
  parent?: ActionParent;
  resource: Resource;
  action: CustomAction;
  ids: Id[];
  count: number;
  confirm?: boolean;
  token?: string;
  notice?: NoticeContent;
};

function encode(file: File) {
  return new Promise<{ name: string; data: string }>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error);
    reader.onload = () => resolve({ name: file.name, data: String(reader.result).split(',', 2)[1] });
    reader.readAsDataURL(file);
  });
}

export default function useActionFlow(
  onError: (error: unknown) => void,
  onDone: (message: NoticeContent) => void,
  onRan?: () => void,
  initial?: Step,
) {
  const [asking, setAsking] = useState<Step | undefined>(initial);
  const [running, setRunning] = useState(false);

  const run = async (step: Step, input: Record<string, unknown>, confirmation = '', uploads: ActionFiles = {}) => {
    setRunning(true);
    try {
      const files = Object.fromEntries(await Promise.all(Object.entries(uploads).map(async ([key, file]) => [key, await encode(file)])));
      const body = { ids: step.ids, input, confirmation, files, continuation: step.token, parent: step.parent };
      const { feedback, message, job, redirect, download, next } = await request<ActionDone>(
        `${endpoint(step.resource)}/actions/${encodeURIComponent(step.action.key)}`, 'POST', body,
      );
      const notice = feedback?.length ? feedback : message;
      if (next) {
        setAsking({
          resource: step.resource, action: next.action, ids: [], count: next.count,
          token: next.token, notice, parent: step.parent,
        });
        return;
      }
      setAsking(undefined);
      if (job) watchJob(job);
      if (download) saveSent(download);
      onDone(notice);
      if (redirect) open(redirect, notice);
      else onRan?.();
    } catch (error) {
      if (step.token && error instanceof ApiError && error.status === 409) setAsking(undefined);
      throw error;
    } finally {
      setRunning(false);
    }
  };

  const choose = (step: Step) => {
    if (step.confirm || step.action.confirm || step.action.fields.length > 0) setAsking(step);
    else run(step, {}).catch(onError);
  };

  const form = asking && <ActionForm
    key={asking.token ?? asking.action.key}
    action={asking.action}
    actionUrl={`${endpoint(asking.resource)}/actions/${encodeURIComponent(asking.action.key)}`}
    continuation={asking.token}
    parent={asking.parent}
    notice={asking.notice}
    confirm={asking.confirm}
    count={asking.count}
    running={running}
    onRun={(input, confirmation, files) => run(asking, input, confirmation, files)}
    onCancel={() => {
      if (running) return;
      setAsking(undefined);
      if (asking.token) {
        onDone(asking.notice ?? '');
        onRan?.();
      }
    }}
    onError={onError}
  />;
  return { choose, running, form };
}
