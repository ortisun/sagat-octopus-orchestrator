import { FieldProblems } from './FieldProblems';
import { IcebergFields } from './IcebergFields';
import { forwardRef, useId, useState } from 'react';
import type { Ref } from 'react';
import { BodyLink, type BodyNavigation } from './BodyLink';
import { connect, disconnect, setField } from '../../model/edit';
import type { IrDocument, IrNode } from '../../model/ir';
import { kindOf } from '../../model/registry';
import type { HandleSpec } from '../../model/registry';
import { Banner } from '../../ui/Banner';
import { Button } from '../../ui/Button';
import { Field } from '../../ui/Field';
import { FieldEditor } from './fields';
import type { Change } from './fields';
import { DatabaseFields } from './DatabaseFields';
import { ApprovalPolicy, SwitchCases } from './RouteFields';
import { OperatorStages } from './OperatorStages';
import { originOf, withOrigin } from '../../model/scriptOrigin';
import { ScriptPicker } from './ScriptPicker';

export interface NodeNote {
  kind: 'problem' | 'warning' | 'advice';
  text: string;
}

export interface InspectorActions {
  body?: string | undefined;
  bodies?: BodyNavigation;
  replaceLegacy?: (type: string) => void;
  change: Change;
  /** Returns the reason it was refused, or nothing. */
  rename: (from: string, to: string) => string | undefined;
  setFirst: (id: string) => void;
  remove: (id: string) => void;
}

const NOTE_LABEL: Record<NodeNote['kind'], string> = { problem: 'Problem', warning: 'Warning', advice: 'Advice' };
const NOTE_SHAPE: Record<NodeNote['kind'], string> = { problem: '✕', warning: '!', advice: '·' };

function RenameField({ node, disabled, rename }: { node: IrNode; disabled: boolean; rename: InspectorActions['rename'] }) {
  const [draft, setDraft] = useState<{ id: string; text: string } | undefined>();
  const [error, setError] = useState<string | undefined>();
  const text = draft?.id === node.id ? draft.text : node.id;
  const apply = () => {
    if (text === node.id) return;
    const reason = rename(node.id, text);
    setError(reason);
    if (reason === undefined) setDraft(undefined);
  };
  return (
    <div className="wf-rename">
      <Field label="Id" hint="How other nodes and the run refer to this node." error={error}>
        <input
          type="text"
          value={text}
          disabled={disabled}
          autoComplete="off"
          onChange={(event) => {
            setDraft({ id: node.id, text: event.target.value });
            setError(undefined);
          }}
          onBlur={apply}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              apply();
            }
          }}
        />
      </Field>
      {disabled ? null : (
        <Button onClick={apply} disabled={text === node.id}>
          Rename
        </Button>
      )}
    </div>
  );
}

function optionLabel(doc: IrDocument, id: string): string {
  const node = doc.nodes.find((n) => n.id === id);
  return node ? `${id} (${kindOf(node.type)?.label ?? node.type})` : id;
}

/** The ids a link can point at: every node but this one. */
function targets(doc: IrDocument, selfId: string): string[] {
  return doc.nodes.filter((n) => n.id !== selfId).map((n) => n.id);
}

function SingleLink({ doc, node, handle, disabled, change }: { doc: IrDocument; node: IrNode; handle: HandleSpec; disabled: boolean; change: Change }) {
  const value = typeof node[handle.field] === 'string' ? (node[handle.field] as string) : '';
  const ids = targets(doc, node.id);
  const missing = value !== '' && !ids.includes(value);
  return (
    <Field label={handle.label}>
      <select
        value={value}
        disabled={disabled}
        onChange={(event) => {
          const to = event.target.value;
          change((d) => (to === '' ? disconnect(d, node.id, handle.field) : connect(d, node.id, handle.field, to)), `link:${node.id}:${handle.field}`);
        }}
      >
        <option value="">—</option>
        {missing ? <option value={value}>{value} (no such node)</option> : null}
        {ids.map((id) => (
          <option key={id} value={id}>
            {optionLabel(doc, id)}
          </option>
        ))}
      </select>
    </Field>
  );
}

function ListLink({ doc, node, handle, disabled, change }: { doc: IrDocument; node: IrNode; handle: HandleSpec; disabled: boolean; change: Change }) {
  const raw = node[handle.field];
  const list = Array.isArray(raw) ? raw.filter((t): t is string => typeof t === 'string') : [];
  const [adding, setAdding] = useState('');
  const addId = useId();
  const ids = targets(doc, node.id);
  return (
    <fieldset className="field wf-branches">
      <legend>{handle.label}es</legend>
      {list.length === 0 ? <p className="hint">None yet.</p> : null}
      <ol>
        {list.map((target, index) => (
          <li key={`${target}-${index}`}>
            <span>
              {handle.label} {index + 1}: <code>{target}</code>
            </span>
            {disabled ? null : (
              <Button
                aria-label={`Remove ${handle.label.toLowerCase()} ${index + 1}, ${target}`}
                onClick={() => change((d) => disconnect(d, node.id, handle.field, index), `link:${node.id}:${handle.field}`)}
              >
                Remove
              </Button>
            )}
          </li>
        ))}
      </ol>
      {disabled ? null : (
        <div className="wf-duration-row">
          <label htmlFor={addId} className="visually-hidden">
            Add a {handle.label.toLowerCase()}
          </label>
          <select id={addId} value={adding} onChange={(event) => setAdding(event.target.value)}>
            <option value="">(choose a node)</option>
            {ids.map((id) => (
              <option key={id} value={id}>
                {optionLabel(doc, id)}
              </option>
            ))}
          </select>
          <Button
            disabled={adding === ''}
            onClick={() => {
              change((d) => connect(d, node.id, handle.field, adding), `link:${node.id}:${handle.field}`);
              setAdding('');
            }}
          >
            Add {handle.label.toLowerCase()}
          </Button>
        </div>
      )}
    </fieldset>
  );
}

/** The inspector of the selected node: its id, its fields, where it leads, and what is wrong with it. */
export const NodeInspector = forwardRef(function NodeInspector(
  { doc, node, disabled: readOnly, available = true, notes, actions }: { available?: boolean; doc: IrDocument; node: IrNode; disabled: boolean; notes: readonly NodeNote[]; actions: InspectorActions },
  ref: Ref<HTMLHeadingElement>,
) {
  const spec = kindOf(node.type);
  const replacement = spec?.replacement;
  const disabled = readOnly || !available;
  const first = doc.entrypoint === node.id;
  return (
    <div className="wf-inspector-body">
      <h2 ref={ref} tabIndex={-1}>
        {spec?.label ?? node.type}: {node.id}
      </h2>
      {spec ? (
        <p className="hint">{spec.description}</p>
      ) : (
        <Banner tone="warn">This kind of node ({node.type}) is not one this Studio knows. It is kept as it is and cannot be edited here.</Banner>
      )}
      {!available && spec && <Banner tone="warn">{replacement ? 'The platform no longer runs this kind of node.' :
        node.type === 'agent' ? 'Agent execution is not available yet.' : 'This server or graph does not enable this kind of node.'}</Banner>}
      {!available && <details><summary>Original values</summary><pre>{JSON.stringify(node, null, 2)}</pre></details>}
      {!readOnly && replacement && actions.replaceLegacy && <Button onClick={() => actions.replaceLegacy?.(replacement)}>
        {replacement === 'forEach' ? 'Add a For each here' : 'Add an Approval here'}
      </Button>}
      {!readOnly && !available && <Button variant="danger" onClick={() => actions.remove(node.id)}>Delete node</Button>}

      {node.type === 'approval' ? <ApprovalPolicy node={node} disabled={disabled} change={actions.change} /> : null}
      {node.type === 'approval' && <FieldProblems at="policy" />}
      <RenameField node={node} disabled={disabled} rename={actions.rename} />

      {node.type === 'forEach' && <OperatorStages node={node} disabled={disabled} change={actions.change} />}
      {node.type === 'forEach' && <FieldProblems at="operators" />}
      {node.type === 'icebergWrite' && <IcebergFields node={node} disabled={disabled} change={actions.change} />}
      {node.type === 'database' ? <DatabaseFields node={node} disabled={disabled} change={actions.change} /> : null}

      {(spec?.fields ?? []).map((field) => (
        <div key={field.name}>
          {node.type === 'script' && field.name === 'artifactDigest' ? <ScriptPicker body={actions.body} origin={originOf(doc, actions.body, node.id)} node={node} disabled={disabled} change={actions.change} /> : null}
          {field.name === 'body' && actions.bodies ?
            <BodyLink nav={actions.bodies} name={typeof node['body'] === 'string' ? node['body'] : ''} disabled={disabled}
              set={value => actions.change(d => setField(d, node.id, 'body', value), node.id + ':body')} />
            : <FieldEditor spec={field} node={node} disabled={disabled}
              change={node.type === 'script' && ['artifactDigest', 'language'].includes(field.name)
                ? (edit, key) => actions.change(d => withOrigin(edit(d), actions.body, node.id, undefined), key)
                : actions.change} />}
          <FieldProblems at={field.name} />
        </div>
      ))}

      {(spec?.handles ?? []).length > 0 ? (
        <section aria-label="Where this node leads">
          <h3>Leads to</h3>
          {(spec?.handles ?? []).map((handle) =>
            <div key={handle.field}>
              {handle.edge === 'case' ? (
                <SwitchCases doc={doc} node={node} disabled={disabled} change={actions.change} />
              ) : handle.multiple ? (
                <ListLink doc={doc} node={node} handle={handle} disabled={disabled} change={actions.change} />
              ) : (
                <SingleLink doc={doc} node={node} handle={handle} disabled={disabled} change={actions.change} />
              )}
              <FieldProblems at={handle.field} />
            </div>,
          )}
        </section>
      ) : null}

      {disabled ? null : (
        <div className="wf-inspector-actions">
          <Button onClick={() => actions.setFirst(node.id)} disabled={first} aria-describedby={first ? 'wf-first-note' : undefined}>
            Set as first step
          </Button>
          {first ? (
            <span id="wf-first-note" className="hint">
              This is the first step.
            </span>
          ) : null}
          <Button variant="danger" onClick={() => actions.remove(node.id)}>
            Delete node
          </Button>
        </div>
      )}

      {notes.length > 0 ? (
        <section aria-label="Checks for this node">
          <h3>Checks for this node</h3>
          <ul className="wf-notes">
            {notes.map((note, index) => (
              <li key={index} data-kind={note.kind}>
                <span aria-hidden="true">{NOTE_SHAPE[note.kind]}</span> <strong>{NOTE_LABEL[note.kind]}.</strong> {note.text}
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </div>
  );
});
