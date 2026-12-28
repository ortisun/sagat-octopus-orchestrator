import { useState } from 'react';
import { ArrowRight, Database, Plus } from 'lucide-react';
import { Link } from 'react-router';
import { isApiError } from '../../api/errors';
import { Banner } from '../../ui/Banner';
import { sources, sourceKeys, sourceLabel } from './sources';
import type { Source } from './sources';
import '../../styles/integrations.css';
import { useQuery } from '@tanstack/react-query';
import { useApp, useCan, useNamespace } from '../../app/context';
import { Button } from '../../ui/Button';
import { ErrorState } from '../../ui/ErrorState';
import { Dialog } from '../../ui/Dialog';
import { integrationsApi } from './api';
import type { Connector } from './api';
import { NetworkAccess } from './NetworkAccess';
import { IntegrationForm } from './IntegrationForm';
import '../../styles/namespaces.css';

function DatabaseLink() {
  const allowed = useCan('namespace:read');
  return allowed ? <Link className="btn" to="/connections">
    <Database size={16} aria-hidden="true" /> Database connections <ArrowRight size={15} aria-hidden="true" />
  </Link> : null;
}

export function IntegrationsPage() {
  const { ep } = useApp();
  const current = useNamespace();
  const allowed = useCan('event:read');
  const namespaces = useQuery({ queryKey: ['namespaces'], queryFn: ({ signal }) => ep.namespaces(signal) });
  const namespace = namespaces.data?.items.find((item) => item.slug === current);
  if (!allowed) return <section><h1>Integrations</h1><DatabaseLink /><p>Viewing event sources requires event:read permission.</p></section>;
  if (namespaces.error) return <ErrorState error={namespaces.error} what="Loading namespaces" />;
  if (!namespace) return <section><h1>Integrations</h1><p>Select a namespace to manage its integrations.</p></section>;
  return <IntegrationList key={namespace.id} namespace={namespace.id} />;
}

function IntegrationList({ namespace }: { namespace: string }) {
  const { api } = useApp();
  const canManage = useCan('event:manage');
  const canNetwork = useCan('egress:manage');
  const service = integrationsApi(api, namespace);
  const list = useQuery({ queryKey: ['integrations', namespace], queryFn: ({ signal }) => service.list(signal), refetchInterval: 15_000 });
  const [editing, setEditing] = useState<Connector | Source | null>(null);
  const unavailable = isApiError(list.error) && list.error.status === 404;
  const canAdd = canManage && !unavailable && !!list.data;
  return <section className="integrations-page" aria-labelledby="integrations-title">
    <div className="namespaces-heading">
      <h1 id="integrations-title">Integrations</h1>
      <div className="integration-actions">
        <DatabaseLink />
        {canAdd ? <Button variant="primary" onClick={() => setEditing('KAFKA')}><Plus size={16} aria-hidden="true" />New integration</Button> : null}
      </div>
    </div>
    {canAdd ? <>
      <h2>Add an event source</h2>
      <div className="integration-sources">
        {sourceKeys.map(source => {
          const item = sources[source];
          return <button key={source} type="button" aria-label={`Add ${sourceLabel(source)}`} onClick={() => setEditing(source)}>
            <item.icon aria-hidden="true" size={21} />
            <span>{item.label}<small>{'detail' in item ? item.detail : 'via SQS'}</small></span>
            <Plus size={16} aria-hidden="true" />
          </button>;
        })}
      </div>
    </> : null}
    <h2>Event integrations</h2>
    {canNetwork ? <NetworkAccess namespace={namespace} /> : <p className="hint">A namespace administrator must allow the broker hosts and ports in its network access policy.</p>}
    {list.isPending ? <p role="status">Loading integrations…</p> : null}
    {unavailable ? <Banner tone="warn" title="Event connectors are unavailable.">
      Ask your administrator to check the namespace and enable secret storage on the API and execution engine.
      {' '}<Button onClick={() => { void list.refetch(); }}>Try again</Button>
    </Banner> : list.error ? <ErrorState error={list.error} what="Loading integrations" onRetry={() => { void list.refetch(); }} /> : null}
    {list.data && !unavailable ? <p className="hint">Active enables consumption. Check the runtime column for messages or errors. The deployment manages the internal NATS broker.</p> : null}
    {!unavailable && list.data?.items.length === 0 ? <p className="empty">No integrations configured yet.</p> : null}
    {!unavailable && list.data && list.data.items.length > 0 ? (
      // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- keyboard users must be able to scroll the table
      <div className="namespaces-table" role="region" aria-label="Integrations" tabIndex={0}>
        <table className="data"><caption className="visually-hidden">Broker integrations of this namespace</caption>
          <thead><tr><th scope="col">Name</th><th scope="col">Type</th><th scope="col">Status</th><th scope="col">Credentials</th><th scope="col">Runtime</th><th scope="col">Actions</th></tr></thead>
          <tbody>{list.data.items.map((item) => <tr key={item.id}><th scope="row">{item.slug}</th><td>{item.kind}</td><td>{item.status === 'ACTIVE' ? 'Active' : 'Paused'}</td><td>{item.secretName ? 'Configured' : 'None'}</td><td>{item.health.lastError ?? (item.health.lastMessageAt ? 'Messages received' : 'No messages received yet')}</td><td>{canManage ? <Button aria-label={`Edit integration ${item.slug}`} onClick={() => setEditing(item)}>Edit</Button> : 'Read only'}</td></tr>)}</tbody>
        </table>
      </div>
    ) : null}
    <Dialog open={editing !== null} title={typeof editing === 'string' ? 'New integration' : 'Edit integration'} onClose={() => setEditing(null)}>
      {editing !== null ? <IntegrationForm namespace={namespace} initialSource={typeof editing === 'string' ? editing : editing.kind} connector={typeof editing === 'string' ? undefined : editing} onClose={() => setEditing(null)} /> : null}
    </Dialog>
  </section>;
}
