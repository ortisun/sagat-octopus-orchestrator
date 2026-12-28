import { Field } from './Field';
import { DateTimePicker } from './DateTimePicker';

export function FilterField({ name, label, choices, time = false }: {
  name: string; label: string; choices?: string[]; time?: boolean;
}) {
  const list = choices ? `options-${name}` : undefined;
  return <>
    <Field label={label}>
      {time ? <DateTimePicker name={name} pickerLabel={label} output="local" /> : <input type="text" name={name} list={list} maxLength={255} />}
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
