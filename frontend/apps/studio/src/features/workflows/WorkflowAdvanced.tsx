import { FieldProblems } from './FieldProblems';
import { useState } from 'react';
import { useCapabilities } from '../../api/capabilities';
import { isObject } from '../../model/ir';
import type { IrDocument } from '../../model/ir';
import { Button } from '../../ui/Button';
import { Field } from '../../ui/Field';
import { DurationInput, NumberInput, type Change } from './fields';
import { StructuredField, numeric, patch, textValue } from './StructuredFields';

const operationName = /^[A-Za-z0-9][A-Za-z0-9_.:-]{0,127}$/;

function Operations({ group, raw, allowReset, save }: {
  group: 'queries' | 'updates'; raw: unknown; allowReset: boolean; save: (value: unknown, key: string) => void;
}) {
  const [name, setName] = useState('');
  const update = group === 'updates';
  const label = update ? 'Update' : 'Query';
  const entries = isObject(raw) ? raw : {};
  const available = operationName.test(name) && !Object.hasOwn(entries, name) && Object.keys(entries).length < 32;
  const add = () => {
    if (!available) return;
    const op = { argsSchema: {}, resultSchema: {}, disclosure: 'declared-business-result-v1',
      ...(update ? { state: 'state', result: 'state' } : { expression: 'state' }) };
    save(patch(entries, name, op), 'add:' + name);
    setName('');
  };
  if (raw !== undefined && !isObject(raw)) return <p>Invalid {group}. The original value is preserved.</p>;
  return <section aria-label={update ? 'Updates' : 'Queries'}>
    <h4>{update ? 'Updates' : 'Queries'}</h4>
    {Object.entries(entries).map(([id, op]) => {
      if (!isObject(op)) return <p key={id}>Invalid {label} {id}. The original value is preserved.</p>;
      const write = (field: string, value: unknown) => save(patch(entries, id, patch(op, field, value)), id + ':' + field);
      const locked = !allowReset && Object.hasOwn(op, 'reapplyOnReset');
      return <fieldset key={id}>
        <legend>{label} {id}</legend>
        <StructuredField label={id + ' argument schema'} value={op['argsSchema']} save={v => write('argsSchema', v)} />
        <StructuredField label={id + ' result schema'} value={op['resultSchema']} save={v => write('resultSchema', v)} />
        {(update ? ['validate', 'state', 'result'] : ['expression']).map(key => <Field key={key} label={id + ' ' + key}>
          <input value={textValue(op[key])} onChange={e => write(key, e.target.value || undefined)} />
        </Field>)}
        {update && <label><input type="checkbox" disabled={!allowReset} checked={op['reapplyOnReset'] === true}
          onChange={e => write('reapplyOnReset', e.target.checked || undefined)} /> Reapply {id} on reset</label>}
        {locked && <p className="hint">This server cannot edit the reset option. The operation is kept.</p>}
        <FieldProblems at={'state/' + group + '/' + id} />
        <Button disabled={locked} onClick={() => save(patch(entries, id, undefined), 'remove:' + id)}>Remove {id}</Button>
      </fieldset>;
    })}
    <Field label={label + ' name'} hint="Use a unique name starting with a letter or digit.">
      <input value={name} maxLength={128} onChange={e => setName(e.target.value)} />
    </Field>
    <Button disabled={!available} onClick={add}>Add {update ? 'update' : 'query'}</Button>
  </section>;
}

function StateFields({ state, set }: { state: Record<string, unknown>; set: (field: string, value: unknown, key?: string) => void }) {
  const { resetReapply } = useCapabilities();
  return <>
    <StructuredField label="State schema" value={state['schema']} save={v => set('schema', v)} />
    <FieldProblems at="state/schema" />
    <Field label="Initial state"><input value={textValue(state['initial'])} onChange={e => set('initial', e.target.value)} /></Field>
    <FieldProblems at="state/initial" />
    <p className="hint">Query and update results are disclosed to authorized callers as business results.</p>
    {(['queries','updates'] as const).map(group =>
      <Operations key={group} group={group} raw={state[group]} allowReset={resetReapply} save={(value, key) => set(group, value, key)} />)}
  </>;
}

export function WorkflowAdvanced({ doc, disabled, change }: { doc: IrDocument; disabled: boolean; change: Change }) {
  const set = (section: string) => (field: string, value: unknown, key = '') => change(d => {
    const next = patch(d[section], field, value);
    const result = { ...d };
    if (next === undefined) delete result[section];
    else result[section] = next;
    return result;
  }, section + ':' + field + ':' + key);
  const state = doc['state'];
  const limits = isObject(doc['limits']) ? doc['limits'] : {};
  const policy = isObject(doc['chainPolicy']) ? doc['chainPolicy'] : {};
  return <>
    <details>
      <summary>Limits and continuation</summary>
      <NumberInput label="Maximum instances" value={numeric(limits['maxInstances'])} min={1} max={100000} disabled={disabled} onCommit={v => set('limits')('maxInstances', v)} />
      <FieldProblems at="limits/maxInstances" />
      <NumberInput label="Maximum depth" value={numeric(limits['maxDepth'])} min={1} max={8} disabled={disabled} onCommit={v => set('limits')('maxDepth', v)} />
      <FieldProblems at="limits/maxDepth" />
      <NumberInput label="Maximum segments" value={numeric(policy['maxSegments'])} min={1} max={10000} disabled={disabled} onCommit={v => set('chainPolicy')('maxSegments', v)} />
      <FieldProblems at="chainPolicy/maxSegments" />
      <DurationInput label="Chain timeout" value={numeric(policy['timeoutMs'])} disabled={disabled} onCommit={v => set('chainPolicy')('timeoutMs', v)} />
      <FieldProblems at="chainPolicy/timeoutMs" />
    </details>
    <details>
      <summary>Declared state</summary>
      <fieldset disabled={disabled}>
        <legend>State and operations</legend>
        {state === undefined ? <Button onClick={() => change(d => ({ ...d, state: { schema: { type: 'object' }, initial: 'input' } }), 'state:add')}>Add state</Button>
          : isObject(state) ? <StateFields state={state} set={set('state')} /> : <p>Invalid state declaration. Its original value is preserved.</p>}
      </fieldset>
    </details>
  </>;
}
