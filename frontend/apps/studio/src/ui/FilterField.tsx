import { Field } from './Field';

export function FilterField({ name, label, choices, time = false }: {
  name: string; label: string; choices?: string[]; time?: boolean;
}) {
  const list = choices ? `options-${name}` : undefined;
  return <>
    <Field label={label}>
      <input type={time ? 'datetime-local' : 'text'} name={name} list={list} maxLength={time ? undefined : 255} />
    </Field>
    {choices ? <datalist id={list}>{choices.map(value => <option key={value} value={value} />)}</datalist> : null}
  </>;
}

export function ChoiceField({ label, values, value, onChange }: {
  label: string; values: string[]; value: string; onChange: (value: string) => void;
}) {
  return <Field label={label}>
    <select value={value} onChange={event => onChange(event.target.value)}>
      <option value="">Choose…</option>
      {values.map(item => <option key={item} value={item}>{item}</option>)}
    </select>
  </Field>;
}
