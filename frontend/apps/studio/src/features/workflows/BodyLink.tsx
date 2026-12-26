import { useId } from 'react';
import { isNodeId } from '../../model/ir';
import { Button } from '../../ui/Button';
import { Field } from '../../ui/Field';

export interface BodyNavigation {
  names: string[];
  open: (name: string) => void;
  create: (name: string) => void;
}

export function BodyLink({ name, disabled, set, nav }: { name: string; disabled: boolean; set: (value: string) => void; nav: BodyNavigation }) {
  const id = useId();
  return <>
    <Field label="Body" hint="Choose a body or type a new name.">
      <input type="text" list={id} value={name} onChange={event => set(event.target.value)} disabled={disabled} />
    </Field>
    <datalist id={id}>{nav.names.map(key => <option key={key} value={key} />)}</datalist>
    {nav.names.includes(name) ? <Button onClick={() => nav.open(name)}>Open body {name}</Button>
      : !disabled && isNodeId(name) ? <Button onClick={() => nav.create(name)}>Create body {name}</Button> : null}
  </>;
}
