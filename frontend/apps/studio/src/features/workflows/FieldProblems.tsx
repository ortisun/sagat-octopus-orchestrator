import { createContext, useContext, useMemo } from 'react';
import type { ReactNode } from 'react';
import type { ProblemView } from './validationModel';

const Problems = createContext<ReadonlyMap<string, ProblemView[]>>(new Map());

/** Index pointer prefixes once per response, scoped to the open inspector. */
export function InspectorProblems({ problems, selected, children }: {
  problems: readonly ProblemView[] | undefined; selected: string | undefined; children: ReactNode;
}) {
  const fields = useMemo(() => {
    const byPath = new Map<string, ProblemView[]>();
    for (const problem of problems ?? []) {
      if (!problem.path || problem.nodeId !== selected) continue;
      const path = selected === undefined ? problem.path : problem.path.replace(/^\/(?:bodies\/[^/]+\/)?nodes\/\d+\//, '/');
      const parts = path.slice(1).split('/', 5);
      for (let i = 1; i <= parts.length; i++) {
        const prefix = parts.slice(0, i).join('/');
        const group = byPath.get(prefix);
        if (group) group.push(problem);
        else byPath.set(prefix, [problem]);
      }
    }
    return byPath;
  }, [problems, selected]);
  return <Problems.Provider value={fields}>{children}</Problems.Provider>;
}

export function FieldProblems({ at }: { at: string }) {
  const items = useContext(Problems).get(at);
  if (!items?.length) return null;
  return <ul className="wf-notes" aria-label={'Problems at ' + at}>
    {items.map(({ message, path }, i) =>
      <li key={i} data-kind="problem"><code>{path}</code> {message}</li>)}
  </ul>;
}
