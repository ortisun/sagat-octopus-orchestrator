import { connect, disconnect, setField } from '../../model/edit';
import { isObject } from '../../model/ir';
import type { IrDocument, IrNode } from '../../model/ir';
import { Button } from '../../ui/Button';
import { Field } from '../../ui/Field';
import type { Change } from './fields';

interface Props {
  node: IrNode;
  disabled: boolean;
  change: Change;
}

export function ApprovalPolicy({ node, disabled, change }: Props) {
  const policy = isObject(node['policy']) ? node['policy'] : {};
  const roles: unknown[] = Array.isArray(policy['roles']) ? policy['roles'] : [];
  const update = (patch: Record<string, unknown>) =>
    change((doc) => setField(doc, node.id, 'policy', { ...policy, ...patch }), `policy:${node.id}`);
  return (
    <fieldset disabled={disabled}>
      <legend>Who may decide</legend>
      {['admin', 'developer', 'operator'].map((role) => (
        <label key={role}>
          <input type="checkbox" checked={roles.includes(role)} onChange={(event) =>
            update({ roles: event.target.checked ? [...roles, role] : roles.filter((value) => value !== role) })} />
          {role}
        </label>
      ))}
      <label>
        <input type="checkbox" checked={policy['excludeInitiator'] !== false} onChange={(event) => update({ excludeInitiator: event.target.checked })} />
        Exclude the initiator
      </label>
      {Array.isArray(policy['subjects']) && policy['subjects'].length > 0 ? <p>Additional subjects: {policy['subjects'].join(', ')}</p> : null}
    </fieldset>
  );
}

function text(value: unknown): string {
  return typeof value === 'string' ? value : '';
}

export function SwitchCases({ doc, node, disabled, change }: Props & { doc: IrDocument }) {
  const cases: unknown[] = Array.isArray(node['cases']) ? node['cases'] : [];
  const save = (next: unknown[], field?: string) =>
    change((d) => ({ ...d, nodes: d.nodes.map((n) => n.id === node.id ? { ...n, cases: next } : n) }), field ? `cases:${node.id}:${field}` : `cases:${node.id}`);
  const add = () => {
    let number = cases.length + 1;
    while (cases.some((item) => isObject(item) && item['id'] === `case_${number}`)) number++;
    save([...cases, { id: `case_${number}`, when: '', target: '' }]);
  };
  return (
    <fieldset disabled={disabled}>
      <legend>Cases in evaluation order</legend>
      {cases.map((item, index) => {
        const label = `Case ${index + 1}`;
        if (!isObject(item)) return <p key={index}>{label} is invalid. Repair it in the document.</p>;
        const edit = (key: string, value: string) =>
          save(cases.map((other, i) => i === index ? { ...item, [key]: value } : other), `${index}:${key}`);
        return (
          <fieldset key={index}>
            <legend>{label}</legend>
            <Field label={`${label} id`}><input value={text(item['id'])} onChange={(event) => edit('id', event.target.value)} /></Field>
            <Field label={`${label} condition`}><input value={text(item['when'])} onChange={(event) => edit('when', event.target.value)} /></Field>
            <Field label={`${label} target`}>
              <select value={text(item['target'])} onChange={(event) => {
                const to = event.target.value;
                change((d) => to ? connect(d, node.id, 'cases', to, index) : disconnect(d, node.id, 'cases', index), `link:${node.id}:cases:${index}`);
              }}>
                <option value="">(choose a target)</option>
                {doc.nodes.filter((n) => n.id !== node.id).map((n) => <option key={n.id} value={n.id}>{n.id}</option>)}
              </select>
            </Field>
            <Button disabled={index === 0} onClick={() => {
              const reordered = [...cases];
              reordered.splice(index, 1);
              reordered.splice(index - 1, 0, item);
              save(reordered);
            }}>Move case {index + 1} up</Button>
            <Button disabled={cases.length <= 1} onClick={() => save(cases.filter((_, i) => i !== index))}>Remove case {index + 1}</Button>
          </fieldset>
        );
      })}
      <Button disabled={cases.length >= 32} onClick={add}>Add case</Button>
    </fieldset>
  );
}
