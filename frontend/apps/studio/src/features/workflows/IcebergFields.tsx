import { FieldProblems } from './FieldProblems';
import { useQuery } from '@tanstack/react-query';
import { useApp } from '../../app/context';
import { object } from '../../model/database';
import { setField } from '../../model/edit';
import type { IrNode } from '../../model/ir';
import { Field } from '../../ui/Field';
import { connectionsApi, icebergOf } from '../connections/api';
import { NumberInput, type Change } from './fields';
import { useNamespaceId } from './useIceberg';
import { StructuredField, numeric, patch, textValue } from './StructuredFields';

export function IcebergFields({ node, disabled, change }: { node: IrNode; disabled: boolean; change: Change }) {
  const { api } = useApp();
  const namespace = useNamespaceId();
  const connections = useQuery({ queryKey: ['connections', namespace], enabled: !!namespace && !disabled,
    queryFn: ({ signal }) => connectionsApi(api, namespace!).list(signal) });
  const options = !disabled && connections.isSuccess ? connections.data.items.filter(c => icebergOf(c) && c.status === 'ACTIVE') : [];
  const ref = object(node['connectionRef']);
  const table = object(node['table']);
  const current = textValue(ref['name']);
  const path = table['namespace'];
  const save = (field: string, value: unknown, part = '') => change(d => setField(d, node.id, field, value), node.id + ':' + field + ':' + part);
  return <fieldset disabled={disabled}>
    <legend>Iceberg destination</legend>
    <Field label="Lake connection">
      <select value={current} disabled={disabled || !connections.isSuccess} onChange={e => save('connectionRef', { name: e.target.value })}>
        <option value="">Choose a connection</option>
        {current && !options.some(c => c.name === current) && <option value={current}>{current} (unavailable)</option>}
        {options.map(c => <option key={c.name}>{c.name}</option>)}
      </select>
    </Field>
    <NumberInput label="Connection revision" min={1} max={Number.MAX_SAFE_INTEGER} disabled={disabled}
      value={numeric(ref['revision'])} onCommit={v => save('connectionRef', patch(ref, 'revision', v), 'revision')} />
    <FieldProblems at="connectionRef" />
    <Field label="Table namespace" hint="Separate namespace components with dots.">
      <input value={Array.isArray(path) ? path.join('.') : ''} onChange={e => save('table', { ...table, namespace: e.target.value.split('.') }, 'namespace')} />
    </Field>
    <Field label="Table name"><input value={textValue(table['name'])} onChange={e => save('table', { ...table, name: e.target.value }, 'name')} /></Field>
    <FieldProblems at="table" />
    {['records', 'mapping', 'recordSchema', 'limits', 'upsert', 'overwrite'].map(field =>
      (field !== 'upsert' && field !== 'overwrite' || node['mode'] === field || node[field] !== undefined) &&
      <div key={field}><StructuredField label={field + ' (JSON)'} value={node[field]} list={field === 'mapping'} save={v => save(field, v)} /><FieldProblems at={field} /></div>)}
  </fieldset>;
}
