import { ValidationMessage } from '../../ui/ValidationMessage';
import { useQuery } from '@tanstack/react-query';
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { useCan } from '../../app/context';
import { scriptOrigin, withOrigin } from '../../model/scriptOrigin';
import { setField } from '../../model/edit';
import type { IrNode } from '../../model/ir';
import { Banner } from '../../ui/Banner';
import { Button } from '../../ui/Button';
import { Dialog } from '../../ui/Dialog';
import { ErrorState } from '../../ui/ErrorState';
import { Field } from '../../ui/Field';
import type { ScriptsApi, ScriptSummary, ScriptVersionSummary } from '../scripts/api';
import { CreateScriptDialog } from '../scripts/CreateScriptDialog';
import type { DraftSaver } from '../scripts/draft';
import { keys, useScriptList, useVersionList } from '../scripts/queries';
import { useScriptsApi } from '../scripts/useScriptsApi';
import type { Change } from './fields';

const ScriptDraftEditor = lazy(async () => ({ default: (await import('../scripts/ScriptEditorPage')).ScriptDraftEditor }));
type Props = { body: string | undefined; origin: string | undefined; node: IrNode; disabled: boolean; change: Change };

export function ScriptPicker(props: Props) {
  const canRead = useCan('script:read');
  const context = useScriptsApi();
  if (!canRead) return <p className="hint">Picking a script needs the script:read permission. You can still paste the digest of a build below.</p>;
  if (context.state === 'failed') return <ErrorState error={context.error} what="Loading the namespace" onRetry={context.retry} />;
  if (context.state !== 'ready') return <p role="status">{context.state === 'none' ? 'No namespace selected.' : 'Loading the namespace…'}</p>;
  return <Picker key={`${context.api.namespaceId}:${props.body ?? ''}:${props.node.id}:${props.origin ?? ''}`} api={context.api} {...props} />;
}

type Selection = Pick<ScriptSummary, 'id' | 'name' | 'language'>;

function Picker({ api, body, origin, node, disabled, change }: Props & { api: ScriptsApi }) {
  const canWrite = useCan('script:write') && !disabled;
  const [manual, select] = useState<Selection | null>();
  const request = useRef(0);
  useEffect(() => () => { request.current++; }, [disabled, node]);
  const [number, choose] = useState<number>();
  const [panel, show] = useState<'edit' | 'create' | 'copy'>();
  const [closeFailed, setCloseFailed] = useState(false);
  const saver = useRef<DraftSaver | null>(null);
  const { query: scripts, items: listed, denied } = useScriptList(api, 200);
  const options: Selection[] = listed.filter(item => item.namespaceId === api.namespaceId);
  const digest = node['artifactDigest'];
  const language = node['language'];
  const savedNumber = Number(origin?.split('.')[0]);
  const lookup = useQuery({
    queryKey: ['script-origin', api.namespaceId, origin, language, digest, origin ? options.map(item => item.id) : []],
    enabled: !!origin && manual === undefined && scripts.isSuccess && !denied,
    gcTime: 0,
    staleTime: Infinity,
    queryFn: async () => {
      if (!origin || typeof language !== 'string' || typeof digest !== 'string') return null;
      const matches = await Promise.all(options.map(item => scriptOrigin(api.namespaceId, item.id, savedNumber, language, digest)));
      return options[matches.indexOf(origin)]?.id ?? null;
    },
  });
  if (!denied && manual && !options.some(item => item.id === manual.id)) options.push(manual);
  const candidate = manual === undefined ? options.find(item => item.id === lookup.data) : manual;
  const scriptId = candidate?.id ?? '';
  const { query: versions, items, denied: versionsDenied } = useVersionList(api, scriptId, !!candidate && !denied, 50);
  const ready = items.filter(v => v.scriptId === scriptId && v.status === 'READY' && v.artifactDigest);
  const chosen = ready.find(v => v.number === (manual === undefined ? savedNumber : number) &&
    v.artifactDigest === digest && v.language === language);
  const selected = manual === undefined && !chosen ? undefined : candidate;
  const unresolved = origin && manual === undefined && !chosen && !lookup.isFetching && !versions.isFetching;
  if (denied) return <ErrorState error={scripts.error} what="Loading the scripts" />;
  const onCreated = (script: Selection) => {
    select(script);
    choose(undefined);
    show('edit');
  };
  const apply = async (version: ScriptVersionSummary) => {
    if (disabled || !selected || version.scriptId !== scriptId || version.status !== 'READY' || !version.artifactDigest) return;
    const ticket = ++request.current;
    const hint = await scriptOrigin(api.namespaceId, scriptId, version.number, version.language, version.artifactDigest).catch(() => undefined);
    if (request.current !== ticket) return;
    choose(version.number);
    change(doc => {
      const current = doc.nodes.find(n => n.id === node.id);
      if (current?.type !== 'script' || current['artifactDigest'] !== digest || current['language'] !== language) return doc;
      const updated = setField(setField(doc, node.id, 'artifactDigest', version.artifactDigest), node.id, 'language', version.language);
      return withOrigin(updated, body, node.id, hint);
    }, `script:${node.id}:${scriptId}:${version.number}`);
    show(undefined);
  };
  const close = async () => {
    if (!saver.current || await saver.current.save()) {
      setCloseFailed(false);
      show(undefined);
    } else {
      setCloseFailed(true);
    }
  };

  return (
    <div className="wf-picker">
      {scripts.isError ? <ErrorState error={scripts.error} what="Loading the scripts" onRetry={() => void scripts.refetch()} /> : null}
      {unresolved ? <p className="hint">The saved build is unavailable on these pages. Choose the source explicitly or load more.</p> : null}
      {candidate && versions.isError ? <ErrorState error={versions.error} what="Loading the versions" onRetry={() => void versions.refetch()} /> : null}
      {candidate && !selected && !versionsDenied && versions.hasNextPage ? <Button disabled={versions.isFetching} onClick={() => void versions.fetchNextPage()}>Load older versions</Button> : null}
      <Field label="Script" hint={scripts.isPending ? 'Loading the scripts…' : !scripts.isError && !options.length ? 'This namespace has no scripts yet.' : undefined}>
        <select value={selected?.id ?? ''} disabled={disabled || scripts.isPending} onChange={(event) => {
          request.current++;
          select(options.find((item) => item.id === event.target.value) ?? null);
          choose(undefined);
          show(undefined);
        }}>
          <option value="">(choose a script)</option>
          {options.map((s) => <option key={s.id} value={s.id}>{s.name} ({s.language})</option>)}
        </select>
      </Field>
      {scripts.hasNextPage ? <Button disabled={scripts.isFetching} onClick={() => void scripts.fetchNextPage()}>Load more scripts</Button> : null}
      {canWrite ? <Button onClick={() => show('create')}>New script</Button> : null}
      {selected ? (
        <>
          {canWrite ? <Button onClick={() => show('edit')}>Edit script</Button> : null}
          <Field label="Built version" hint={
            versions.isPending ? 'Loading the versions…' : !ready.length && !versions.isError
              ? versions.hasNextPage ? 'No ready build on these pages.' : 'This script has no version that built successfully.'
              : 'Choosing a ready version pins its digest. The digest alone does not identify the original script.'
          }>
            <select value={chosen?.number ?? ''} disabled={disabled || versions.isPending || versionsDenied} onChange={(event) => {
              const version = ready.find((v) => String(v.number) === event.target.value);
              if (version) void apply(version);
            }}>
              <option value="">(choose a version)</option>
              {ready.map((v) => <option key={v.number} value={v.number}>v{v.number} · {v.language}</option>)}
            </select>
          </Field>
          {!versionsDenied && versions.hasNextPage ? <Button disabled={versions.isFetching} onClick={() => void versions.fetchNextPage()}>Load older versions</Button> : null}
          {canWrite && chosen ? <Button onClick={() => show('copy')}>Copy version</Button> : null}
          {canWrite && chosen && panel === 'copy' ? (
            <CopyVersion api={api} version={chosen} onClose={() => show(undefined)} onCreated={onCreated} />
          ) : null}
          {canWrite ? (
            <Dialog open={panel === 'edit'} title={`Edit ${selected.name}`} onClose={() => void close()}>
              <section className="script-editor">
                <Button onClick={() => void close()}>Close</Button>
                {closeFailed ? (
                  <Banner tone="error">
                    <p>The save could not be confirmed. Keep editing or discard local changes. Previously saved edits stay on the server.</p>
                    <Button onClick={() => {
                      if (saver.current?.discardUnsaved()) {
                        setCloseFailed(false);
                        show(undefined);
                      }
                    }}>Discard local changes and close</Button>
                  </Banner>
                ) : null}
                <Suspense fallback={<p role="status">Loading the editor…</p>}>
                  <ScriptDraftEditor api={api} scriptId={scriptId} embedded={{ saver, apply: version => void apply(version) }} />
                </Suspense>
              </section>
            </Dialog>
          ) : null}
        </>
      ) : null}
      {canWrite ? (
        <CreateScriptDialog api={api} open={panel === 'create'} onClose={() => show(undefined)} onCreated={onCreated} />
      ) : null}
    </div>
  );
}

// Keep the source only while copying. Each opening must authorize a fresh read,
// even when a previous read of this immutable version succeeded.
function CopyVersion({ api, version, onClose, onCreated }: {
  api: ScriptsApi;
  version: ScriptVersionSummary;
  onClose: () => void;
  onCreated: (script: Selection) => void;
}) {
  const copy = useQuery({
    queryKey: [...keys.version(api.namespaceId, version.scriptId, version.number), 'copy'],
    queryFn: ({ signal }) => api.version(version.scriptId, version.number, signal),
    gcTime: 0,
    refetchOnMount: 'always',
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  });
  const source = copy.data;
  if (copy.isSuccess && copy.isFetchedAfterMount && !copy.isFetching && source?.status === 'READY' &&
      source.scriptId === version.scriptId && source.number === version.number &&
      source.artifactDigest === version.artifactDigest && source.language === version.language) {
    return <CreateScriptDialog api={api} open copy={source} onClose={onClose} onCreated={onCreated} />;
  }
  return (
    <>
      {copy.isError ? <ErrorState error={copy.error} what="Reading the version" onRetry={() => void copy.refetch()} />
        : copy.isPending || copy.isFetching || !copy.isFetchedAfterMount ? <p role="status">Reading the selected version…</p>
          : <ValidationMessage>The build no longer matches this selection. Choose a version again.</ValidationMessage>}
      <Button onClick={onClose}>Cancel copy</Button>
    </>
  );
}
