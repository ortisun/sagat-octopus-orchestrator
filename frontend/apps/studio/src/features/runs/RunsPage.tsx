import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router';
import { path } from '../../api/client';
import { isTerminal } from '../../api/follow';
import type { Run } from '../../api/types';
import { useApp, useCan, useNamespace } from '../../app/context';
import { runStatus } from '../../model/status';
import '../../styles/runs.css';
import { useAnnounce } from '../../ui/Announcer';
import { useMediaQuery } from '../../ui/useMediaQuery';
import { Banner } from '../../ui/Banner';
import { Button } from '../../ui/Button';
import { ErrorState } from '../../ui/ErrorState';
import { Field } from '../../ui/Field';
import { ChoiceSearch } from '../../ui/ChoiceSearch';
import { StatusBadge } from '../../ui/StatusBadge';
import { readBusinessPrefix } from './businessId';
import { RUN_STATUSES, shortId } from './display';
import { Elapsed, Moment, NowProvider } from './Now';
import { NotAllowed } from './NotAllowed';
import { originLabel, useVersions, useWorkflowIndex, versionLabel } from './queries';
import type { WorkflowIndex } from './queries';
import { RunListStore } from './runList';
import { BatchFromRuns } from '../batch/BatchFromRuns';
import { StartRun } from './StartRun';
import { ScrollRegion } from './ScrollRegion';
import { clip } from './time';
import { useWindowedRows } from './useWindow';

const PAGE_SIZE = 50;
/** How long the identifier being typed has to rest before the list asks for it. */
const TYPING_MS = 300;
const ROW_ESTIMATE = 56;
const COLUMNS = 6;
/** Below this width the table of six columns does not fit beside the navigation: the runs are shown as cards. */
const CARD_LIST = '(max-width: 74rem)';
const RUN_ID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i;

/** What the address says of the filters: only values the page could have put there count. */
export function readFilters(params: URLSearchParams): { status: string; workflowId: string; business: string } {
  const status = params.get('status') ?? '';
  const workflowId = params.get('workflow') ?? '';
  return {
    status: (RUN_STATUSES as readonly string[]).includes(status) ? status : '',
    workflowId: RUN_ID.test(workflowId) ? workflowId : '',
    business: readBusinessPrefix(params.get('business')),
  };
}

/** Takes a run id the way people paste it (spaces around it, a path in front of it) and tells whether it is one. */
export function parseRunId(text: string): string | undefined {
  const last = text.trim().split('/').filter(Boolean).at(-1) ?? '';
  return RUN_ID.test(last) ? last.toLowerCase() : undefined;
}

export interface RunsPageProps {
  /** The compact list shown beside `/runs/:id` on a wide viewport. */
  variant?: 'page' | 'master';
  selectedRunId?: string;
}

/** `/runs`: the runs of the namespace, newest first, kept up to date while the tab is open. */
export function RunsPage({ variant = 'page', selectedRunId }: RunsPageProps = {}) {
  const allowed = useCan('run:read');
  const namespace = useNamespace();
  // The filters are the address's: a link carries them, the back button and a reload keep them.
  const [params, setParams] = useSearchParams();
  const { status, workflowId, business } = readFilters(params);
  const setFilter = (key: 'status' | 'workflow' | 'business', value: string) =>
    setParams((current) => {
      const next = new URLSearchParams(current);
      if (value === '') next.delete(key);
      else next.set(key, value);
      return next;
    });
  const [origin, setOrigin] = useState('');
  const workflows = useWorkflowIndex();
  // What is typed reaches the address once typing rests; an address that changes by itself (the back button, a link,
  // "Clear filters") is what the field then shows, instead of the field writing its old text over it.
  const [typed, setTyped] = useState(business);
  const written = useRef(business);
  useEffect(() => {
    if (business === written.current) return;
    written.current = business;
    setTyped(business);
  }, [business]);
  useEffect(() => {
    const wanted = readBusinessPrefix(typed.trim());
    if (wanted === business) return undefined;
    const timer = setTimeout(() => {
      written.current = wanted;
      setFilter('business', wanted);
    }, TYPING_MS);
    return () => clearTimeout(timer);
    // `setFilter` is made anew each render and only reads the current address
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [typed, business]);
  const activeFilters = [status, workflowId, origin, business].filter(Boolean).length;
  const [filtersOpen, setFiltersOpen] = useState(variant === 'page' || activeFilters > 0);
  if (!allowed) return <NotAllowed what="Runs" permission="run:read" />;
  return (
    <section className={variant === 'master' ? 'rn-runs-page rn-runs-master-page' : 'rn-runs-page'}>
      <header className="rn-runs-heading">
        <div>
          {variant === 'master' ? <h2>Runs</h2> : <h1>Runs</h1>}
          {variant === 'page' ? <p>Monitor, inspect and operate workflow executions.</p> : null}
        </div>
        {variant === 'page' ? (
          <div className="rn-runs-actions">
            <StartRun choices={(workflows.data?.list ?? []).filter((workflow) => workflow.activeVersion)} />
            <BatchFromRuns filters={{ status, workflowId, origin, businessIdPrefix: business }}{...(workflowId ? { workflowName: workflows.data?.list.find((workflow) => workflow.id === workflowId)?.name } : {})} />
          </div>
        ) : null}
      </header>
      <details className="rn-filter-panel" open={filtersOpen} onToggle={(event) => setFiltersOpen(event.currentTarget.open)}>
        <summary>
          <span>Filters</span>
          {activeFilters > 0 ? <span className="rn-filter-count">{activeFilters} active</span> : <span className="hint">All runs</span>}
        </summary>
        <div className="rn-filters">
          <Field label="Status">
            <select value={status} onChange={(event) => setFilter('status', event.target.value)}>
              <option value="">All statuses</option>
              {RUN_STATUSES.map((value) => (
                <option key={value} value={value}>
                  {runStatus(value).label}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Origin"><select value={origin} onChange={e => setOrigin(e.target.value)}><option value="">All origins</option><option value="AD_HOC_STEP">Ad hoc database step</option><option value="AD_HOC_WORKFLOW">Ad hoc database workflow</option><option value="CONNECTION_PROBE">Connection probe</option></select></Field>
          <Field label="Workflow" hint={workflows.isError ? 'The workflows could not be listed; runs show their ids.' : workflows.data?.truncated ? 'Only the first workflows are listed.' : undefined}
            action={<ChoiceSearch group="workflows" choices={workflows.data?.list ?? []} value={workflowId} onChoose={id => setFilter('workflow', id)} />}>
            <select value={workflowId} onChange={(event) => setFilter('workflow', event.target.value)} disabled={workflows.data === undefined}>
              <option value="">All workflows</option>
              {(workflows.data?.list ?? []).map((workflow) => (
                <option key={workflow.id} value={workflow.id}>
                  {clip(workflow.name, 80)}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Business id starts with" hint="Your own identifier for a run, such as an order number.">
            <input type="search" autoComplete="off" spellCheck={false} maxLength={200} value={typed} onChange={(event) => setTyped(event.target.value)} />
          </Field>
          <div className="rn-filter-actions">
            {activeFilters > 0 ? (
              <Button onClick={() => { setOrigin(''); setTyped(''); setParams((current) => { const next = new URLSearchParams(current); next.delete('status'); next.delete('workflow'); next.delete('business'); return next; }); }}>Clear filters</Button>
            ) : null}
            {variant === 'page' ? <OpenRun /> : null}
          </div>
        </div>
      </details>
      {namespace === undefined ? (
        <p role="status">Waiting for a namespace…</p>
      ) : (
        // A different namespace or filter is a different list: nothing of the last one carries over.
        <RunList
          key={`${namespace}|${status}|${workflowId}|${origin}|${business}`}
          namespace={namespace}
          origin={origin}
          status={status}
          workflowId={workflowId}
          business={business}
          workflows={workflows.data}
          compact={variant === 'master'}
          selectedRunId={selectedRunId}
        />
      )}
    </section>
  );
}

function RunList({
  origin,
  namespace,
  status,
  workflowId,
  business,
  workflows,
  compact,
  selectedRunId,
}: {
  origin: string;
  namespace: string;
  status: string;
  workflowId: string;
  business: string;
  workflows: WorkflowIndex | undefined;
  compact: boolean;
  selectedRunId: string | undefined;
}) {
  const { ep } = useApp();
  const announce = useAnnounce();
  const [store] = useState(
    () =>
      new RunListStore({
        fetchPage: (cursor, signal) => ep.listRuns({ limit: PAGE_SIZE, ...(cursor ? { cursor } : {}), ...(status ? { status } : {}), ...(origin ? { origin } : {}), ...(workflowId ? { workflowId } : {}), ...(business ? { businessIdPrefix: business } : {}) }, signal),
        onLoaded: ({ kind, count, total, hasMore }) => {
          if (kind === 'more') announce(`${count} more runs loaded, ${total} in all${hasMore ? '' : '; that is all of them'}.`);
          else announce(`${total} runs${hasMore ? ', more can be loaded' : ''}.`);
        },
      }),
  );
  useEffect(() => {
    store.start();
    return () => store.dispose();
  }, [store]);
  const snapshot = useSyncExternalStore(store.subscribe, store.getSnapshot);
  const scroller = useRef<HTMLDivElement>(null);
  const { items: windowItems, padTop, padBottom, measure } = useWindowedRows({ count: snapshot.items.length, estimate: ROW_ESTIMATE, scroller });
  const running = useMemo(() => snapshot.items.some((run) => !isTerminal(run.status)), [snapshot.items]);
  const filtered = status !== '' || workflowId !== '' || origin !== '' || business !== '';
  const cards = useMediaQuery(CARD_LIST);
  const asCards = compact || cards;

  return (
    <NowProvider intervalMs={1000} enabled={running}>
      <div className="rn-list-status">
        <Button onClick={() => void store.refresh()} disabled={snapshot.refreshing || snapshot.phase === 'loading'}>
          {snapshot.refreshing ? 'Refreshing…' : 'Refresh'}
        </Button>
        <span className="hint" role="status">
          {snapshot.updatedAt === undefined ? 'Reading the runs…' : `Updated ${new Date(snapshot.updatedAt).toLocaleTimeString()}. The newest runs refresh every 5 seconds while this tab is visible.`}
        </span>
      </div>

      {snapshot.phase === 'error' ? <ErrorState error={snapshot.error} what="Loading the runs" onRetry={() => void store.refresh()} /> : null}
      {snapshot.refreshError !== undefined ? <ErrorState error={snapshot.refreshError} what="Refreshing the runs" /> : null}
      {snapshot.phase === 'loading' ? <p role="status">Loading the runs of {clip(namespace, 60)}…</p> : null}

      {snapshot.phase === 'ready' && snapshot.items.length === 0 ? <p className="empty">{filtered ? 'No run matches these filters.' : `No run has been started in ${clip(namespace, 60)} yet.`}</p> : null}

      {snapshot.items.length > 0 ? (
        <ScrollRegion label="Runs" scroller={scroller}>
          {asCards ? (
            <ul className="rn-master-list" aria-label="Runs, newest first">
              {padTop > 0 ? <li aria-hidden="true" className="rn-pad" style={{ height: padTop }} /> : null}
              {windowItems.map((item) => {
                const itemRun = snapshot.items[item.index];
                return itemRun === undefined ? null : (
                  <RunMasterRow key={itemRun.runId} run={itemRun} index={item.index} measure={measure} workflow={workflows?.byId.get(itemRun.workflowId)} selected={itemRun.runId === selectedRunId} />
                );
              })}
              {padBottom > 0 ? <li aria-hidden="true" className="rn-pad" style={{ height: padBottom }} /> : null}
            </ul>
          ) : (
            <table className="data rn-fixed rn-runs" aria-rowcount={snapshot.items.length + 1}>
              <caption className="visually-hidden">Runs, newest first</caption>
              <thead>
                <tr aria-rowindex={1}>
                  <th scope="col">Run</th>
                  <th scope="col">Workflow</th>
                  <th scope="col">Status</th>
                  <th scope="col">Started</th>
                  <th scope="col">Finished / duration</th>
                  <th scope="col">Started by</th>
                </tr>
              </thead>
              <tbody>
                {padTop > 0 ? (
                  <tr aria-hidden="true" className="rn-pad">
                    <td colSpan={COLUMNS} style={{ height: padTop }} />
                  </tr>
                ) : null}
                {windowItems.map((item) => {
                  const itemRun = snapshot.items[item.index];
                  return itemRun === undefined ? null : <RunRow key={itemRun.runId} run={itemRun} index={item.index} measure={measure} workflows={workflows} />;
                })}
                {padBottom > 0 ? (
                  <tr aria-hidden="true" className="rn-pad">
                    <td colSpan={COLUMNS} style={{ height: padBottom }} />
                  </tr>
                ) : null}
              </tbody>
            </table>
          )}
        </ScrollRegion>
      ) : null}

      {snapshot.moreError !== undefined ? <ErrorState error={snapshot.moreError} what="Loading more runs" onRetry={() => void store.loadMore()} /> : null}
      {snapshot.hasMore ? (
        <p>
          <Button onClick={() => void store.loadMore()} disabled={snapshot.loadingMore}>
            {snapshot.loadingMore ? 'Loading…' : 'Load more'}
          </Button>
        </p>
      ) : null}
      {snapshot.capped ? <Banner tone="info">Showing the newest {snapshot.items.length.toLocaleString()} runs. Narrow the filters to see others.</Banner> : null}
      {snapshot.items.length > 0 ? <p className="hint">{snapshot.items.length.toLocaleString()} runs loaded.</p> : null}
    </NowProvider>
  );
}

function RunMasterRow({
  run,
  index,
  measure,
  workflow,
  selected,
}: {
  run: Run;
  index: number;
  measure: (element: Element | null) => void;
  workflow: WorkflowIndex['list'][number] | undefined;
  selected: boolean;
}) {
  const finished = isTerminal(run.status);
  const workflowLabel = originLabel(run.origin) ?? (workflow ? clip(workflow.name, 80) : `workflow ${shortId(run.workflowId)}`);
  // Opening a run keeps the filters, so the list beside it stays the list that was chosen.
  const { search } = useLocation();
  return (
    <li ref={measure} data-index={index} data-status={run.status} className="rn-master-row">
      <Link to={{ pathname: path`/runs/${run.runId}`, search }} aria-current={selected ? 'page' : undefined}>
        <span className="rn-master-name" title={run.businessId ?? workflowLabel}>
          {run.businessId ? clip(run.businessId, 100) : workflowLabel}
        </span>
        <StatusBadge view={runStatus(run.status)} />
        <span className="rn-master-workflow">{run.businessId ? workflowLabel : `Run ${shortId(run.runId)}`}</span>
        <span className="rn-master-duration">
          {finished ? (run.finishedAt ? <Elapsed from={run.createdAt} to={run.finishedAt} /> : '—') : <Elapsed from={run.createdAt} />}
        </span>
        <span className="rn-master-meta">
          <Moment at={run.createdAt} /> · <code title={run.runId}>{shortId(run.runId)}</code>
        </span>
      </Link>
    </li>
  );
}

function RunRow({ run, index, measure, workflows }: { run: Run; index: number; measure: (element: Element | null) => void; workflows: WorkflowIndex | undefined }) {
  const workflow = workflows?.byId.get(run.workflowId);
  const versions = useVersions(run.origin ? undefined : run.workflowId);
  const finished = isTerminal(run.status);
  const { search } = useLocation();
  return (
    <tr ref={measure} data-index={index} aria-rowindex={index + 2} data-status={run.status}>
      <td>
        <Link className="rn-id" to={{ pathname: path`/runs/${run.runId}`, search }}>
          {run.runId}
        </Link>
        {run.businessId ? (
          <div className="hint">
            <span className="visually-hidden">Business id </span>
            {clip(run.businessId, 80)}
          </div>
        ) : null}
        {run.status === 'MANUAL_REVIEW' ? (
          <div>
            <span className="rn-marker">
              <span aria-hidden="true">☝</span> A person must decide
            </span>
          </div>
        ) : null}
        {run.startDelayedUntil && run.status === 'WAITING' ? (
          <div className="hint">
            Starts <Moment at={run.startDelayedUntil} />
          </div>
        ) : null}
      </td>
      <td>
        {originLabel(run.origin) ?? (workflow ? clip(workflow.name, 80) : `workflow ${shortId(run.workflowId)}`)}
        <div className="hint">{versionLabel(versions.data, run.versionId, workflow?.activeVersion)}</div>
      </td>
      <td>
        <StatusBadge view={runStatus(run.status)} />
      </td>
      <td>
        <Moment at={run.createdAt} />
      </td>
      <td>
        {finished ? (
          run.finishedAt ? (
            <>
              <Moment at={run.finishedAt} />
              <div className="hint">
                took <Elapsed from={run.createdAt} to={run.finishedAt} />
              </div>
            </>
          ) : (
            '—'
          )
        ) : (
          <span>
            running for <Elapsed from={run.createdAt} />
          </span>
        )}
      </td>
      <td>{run.startedBy ? clip(run.startedBy, 60) : '—'}</td>
    </tr>
  );
}

/** Opens a run from its id, wherever the person got it (a log, a ticket, a message). */
function OpenRun() {
  const navigate = useNavigate();
  const [text, setText] = useState('');
  const [invalid, setInvalid] = useState(false);
  return (
    <form noValidate
      className="rn-open-run"
      role="search"
      aria-label="Open a run"
      onSubmit={(event) => {
        event.preventDefault();
        const id = parseRunId(text);
        if (id === undefined) {
          setInvalid(true);
          return;
        }
        setInvalid(false);
        void navigate(path`/runs/${id}`);
      }}
    >
      <Field label="Open a run by id" {...(invalid ? { error: 'That is not a run id. It looks like 01a13037-a113-7388-932b-5659bdd2aa84.' } : {})}>
        <input type="search" className="input" value={text} autoComplete="off" spellCheck={false} onChange={(event) => { setText(event.target.value); setInvalid(false); }} />
      </Field>
      <Button type="submit">Open</Button>
    </form>
  );
}
