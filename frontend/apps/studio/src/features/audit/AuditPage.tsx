import { ValidationMessage } from '../../ui/ValidationMessage';
import { useEffect, useId, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router';
import actions from '../../api/audit-actions.json';
import { path } from '../../api/client';
import { isApiError } from '../../api/errors';
import { useApp, useCan } from '../../app/context';
import { NotFoundPage } from '../../app/NotFoundPage';
import { Button } from '../../ui/Button';
import { Dialog } from '../../ui/Dialog';
import { ErrorState } from '../../ui/ErrorState';
import { ChoiceField, FilterField } from '../../ui/FilterField';
import { TraceLink } from '../runs/TraceLink';
import { downloadAudit, readPage } from './records';
import type { AuditRecord, Filters } from './records';
import '../../styles/audit.css';

export function AuditPage() {
  return useCan('audit:read') ? <AuditLog /> : <NotFoundPage />;
}

function AuditLog() {
  const [filters, setFilters] = useState<Filters>({});
  const [pages, setPages] = useState<string[]>([]);
  const [revision, setRevision] = useState(0);
  const [invalid, setInvalid] = useState(false);

  function apply(next: Filters) {
    setInvalid(false);
    setFilters(next);
    setPages([]);
    setRevision(r => r + 1);
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const text = (name: string) => {
      const value = form.get(name);
      return typeof value === 'string' && value.length ? value : undefined;
    };
    const date = (name: string) => {
      const value = text(name);
      return value ? new Date(value) : undefined;
    };
    const from = date('from');
    const to = date('to');
    if ((from && !Number.isFinite(+from)) || (to && !Number.isFinite(+to)) || (from && to && from >= to)) {
      setInvalid(true);
      return;
    }
    apply({ action: text('action'), actor: text('actor'), resourceType: text('resourceType'), resourceId: text('resourceId'), from: from?.toISOString(), to: to?.toISOString() });
  }

  return <section className="audit" aria-labelledby="audit-title">
    <header>
      <h1 id="audit-title">Audit log</h1>
      <p>All namespaces in this tenant. Times are local. Reading this log is recorded.</p>
    </header>
    <form noValidate onSubmit={submit} onReset={() => apply({})} autoComplete="off">
      <div className="audit-fields">
        <FilterField name="action" label="Action" choices={actions.filter(a => a !== 'access.denied.cross_tenant')} />
        <FilterField name="actor" label="Actor" />
        <FilterField name="resourceType" label="Resource type" />
        <FilterField name="resourceId" label="Resource ID" />
        <FilterField name="from" label="From (inclusive)" time />
        <FilterField name="to" label="Until (exclusive)" time />
      </div>
      {invalid ? <ValidationMessage>Choose a valid start time before the end time.</ValidationMessage> : null}
      <div className="audit-controls">
        <Button variant="primary" type="submit">Apply filters</Button>
        <Button type="reset">Clear filters</Button>
      </div>
    </form>
    <Results key={revision + '/' + pages.length} filters={filters} pages={pages} setPages={setPages} />
  </section>;
}

function Results({ filters, pages, setPages }: { filters: Filters; pages: string[]; setPages: (pages: string[]) => void }) {
  const { api, settings } = useApp();
  const [selected, select] = useState<AuditRecord>();
  const [message, setMessage] = useState('');
  const [failure, setFailure] = useState<unknown>();
  const controller = useRef<AbortController | null>(null);
  useEffect(() => () => controller.current?.abort(), []);
  // Each mounted page owns its own short-lived result. Keep personal filters out of cache keys.
  const instance = useId();
  const query = useQuery({
    queryKey: ['audit', instance],
    queryFn: ({ signal }) => readPage(api, filters, pages.at(-1), signal),
    gcTime: 0,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  });
  async function download() {
    if (controller.current) return;
    const job = new AbortController();
    controller.current = job;
    setMessage('Downloading…');
    setFailure(undefined);
    try {
      const result = await downloadAudit(api, filters, job.signal);
      if (!job.signal.aborted) setMessage(result);
    } catch (error) {
      if (!job.signal.aborted) {
        setFailure(error);
        setMessage('');
      }
    } finally {
      controller.current = null;
    }
  }

  if (query.isError) return <ErrorState error={query.error} what="Loading audit records" onRetry={() => void query.refetch()} />;
  if (query.isPending) return <p role="status">Loading audit records…</p>;
  if (isApiError(failure) && (failure.status === 401 || failure.status === 403)) return <ErrorState error={failure} what="Reading audit records" />;
  const { items, nextCursor } = query.data;
  return <>
    <div className="audit-controls">
      <Button disabled={!items.length || message === 'Downloading…'} onClick={() => void download()}>Download JSON lines</Button>
      <span>All pages matching the applied filters, up to 10,000 records, 250 pages or 32 MiB. May contain personal data.</span>
    </div>
    {message ? <p role="status">{message}</p> : null}
    {failure ? <ErrorState error={failure} what="Downloading audit records" /> : null}
    {!items.length ? <p>No matching records on this page.</p> :
      <div className="audit-scroll">
        <table aria-label="Audit records">
          <thead><tr><th>Time</th><th>Actor</th><th>Action</th><th>Resource</th><th>Reason</th></tr></thead>
          <tbody>{items.map(row => <tr key={row.id}>
            <td><time dateTime={row.createdAt}>{new Date(row.createdAt).toLocaleString()}</time></td>
            <td>{row.actor}</td>
            <td><Button onClick={() => select(row)}>{row.action}</Button></td>
            <td>{row.resourceType} <code>{row.resourceId}</code></td>
            <td>{row.reason ?? '—'}</td>
          </tr>)}</tbody>
        </table>
      </div>}
    <nav className="audit-controls" aria-label="Audit pages">
      <Button disabled={!pages.length} onClick={() => setPages(pages.slice(0, -1))}>Previous page</Button>
      <span>Page {pages.length + 1}</span>
      <Button disabled={!nextCursor || pages.includes(nextCursor)} onClick={() => nextCursor && setPages([...pages, nextCursor])}>Next page</Button>
    </nav>
    <Dialog open={!!selected} title="Audit record" onClose={() => select(undefined)}>
      {selected ? <div className="audit-detail">
        <h3>{selected.action}</h3>
        <p>{selected.actor} · {new Date(selected.createdAt).toLocaleString()}</p>
        <p>{selected.resourceType} <code>{selected.resourceId}</code></p>
        <p>{selected.reason ?? 'No reason recorded.'}</p>
        <p>Record <code>{selected.id}</code></p>
        {selected.traceId ? <p>Trace <code>{selected.traceId}</code> <TraceLink template={settings.traceUrl} traceId={selected.traceId} /></p> : null}
        <div className="audit-controls"><ResourceLink record={selected} /><Button onClick={() => select(undefined)}>Close</Button></div>
      </div> : null}
    </Dialog>
  </>;
}

function ResourceLink({ record }: { record: AuditRecord }) {
  const { session, ep, namespace } = useApp();
  const [choice, choose] = useState('');
  const id = record.resourceId;
  const namespaces = useQuery({ queryKey: ['namespaces'], queryFn: ({ signal }) => ep.namespaces(signal) });
  if (!/^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i.test(id)) return null;
  if (record.resourceType === 'namespace') return session.can('namespace:read') ? <Link to="/namespaces">Open namespaces</Link> : null;
  const targets: Record<string, [string, string, string]> = {
    run: ['run:read', 'run', path`/runs/${id}`],
    workflow: ['definition:read', 'workflow', path`/workflows/${id}`],
    schedule: ['schedule:read', 'schedule', path`/schedules/${id}`],
    script: ['script:read', 'script', path`/scripts/${id}`],
    database_connection: ['namespace:read', 'connections', '/connections'],
  };
  if (!Object.hasOwn(targets, record.resourceType)) return null;
  const [permission, label, to] = targets[record.resourceType]!;
  if (!session.can(permission)) return null;
  const values = namespaces.data?.items.map(n => n.slug) ?? [];
  return <>
    <p>This record does not identify a namespace. Choose where to look for the resource.</p>
    <ChoiceField label="Resource namespace" values={values} value={choice} onChange={choose} />
    {values.includes(choice) ? <Link to={to} onClick={() => namespace.set(choice)}>Open {label} in {choice}</Link> : null}
  </>;
}
