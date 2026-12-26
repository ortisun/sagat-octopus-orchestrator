import { useCapabilities } from '../../api/capabilities';
import { setField } from '../../model/edit';
import { isObject } from '../../model/ir';
import type { IrNode } from '../../model/ir';
import { Button } from '../../ui/Button';
import { Field } from '../../ui/Field';
import type { Change } from './fields';

const parameters = new Map([
  ['filter', 'where'], ['map', 'select'], ['flatMap', 'select'], ['distinct', 'by'],
  ['skip', 'count'], ['take', 'count'], ['window', 'count'],
]);
function stage(operator: string) {
  const field = parameters.get(operator)!;
  return { [operator]: { [field]: field === 'count' ? 1 : operator === 'filter' ? 'true' : 'element' } };
}

export function OperatorStages({ node, disabled, change }: { node: IrNode; disabled: boolean; change: Change }) {
  const { collectionOperators } = useCapabilities();
  const raw = node['operators'];
  const stages: unknown[] = Array.isArray(raw) ? raw : [];
  const malformed = raw !== undefined && !Array.isArray(raw);
  const write = (values: unknown[], key?: string) =>
    change(doc => setField(doc, node.id, 'operators', values.length ? values : undefined), key ?? '');
  return <fieldset className="field" disabled={disabled || !collectionOperators || malformed}>
    <legend>Collection operators</legend>
    {!collectionOperators && <p className="hint">This server does not enable operator editing. Saved stages are kept.</p>}
    {malformed && <p>Invalid stage list. Its original value is kept.</p>}
    {stages.map((entry, index) => {
      const label = 'Stage ' + (index + 1);
      const name = isObject(entry) && Object.keys(entry).length === 1 ? Object.keys(entry)[0]! : '';
      const field = parameters.get(name);
      const config = isObject(entry) ? entry[name] : undefined;
      const replace = (next: unknown, key?: string) => write(stages.map((item, i) => i === index ? next : item), key);
      return <div key={index}>
        {field && isObject(config) ? <>
          <Field label={label + ' operator'}><select value={name} onChange={event => replace(stage(event.target.value))}>
            {[...parameters.keys()].map(key => <option key={key}>{key}</option>)}
          </select></Field>
          <Field label={label + ' ' + field}><input type={field === 'count' ? 'number' : 'text'}
            value={typeof config[field] === 'string' || typeof config[field] === 'number' ? config[field] : ''} onChange={event => {
              const value = event.target.value;
              replace({ [name]: { ...config, [field]: field === 'count' && value !== '' ? Number(value) : value } }, node.id + ':' + index + ':' + field);
            }} /></Field>
        </> : <p>Unrecognized stage. Kept as written.</p>}
        <Button aria-label={'Remove stage ' + (index + 1)} onClick={() => write(stages.filter((_, i) => i !== index))}>Remove</Button>
      </div>;
    })}
    <Button disabled={stages.length >= 8} onClick={() => write([...stages, stage('filter')])}>Add stage</Button>
  </fieldset>;
}
