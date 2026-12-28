import { useState } from 'react';
import { isObject } from '../../model/ir';
import { parseAuthoringJson } from '../../model/safeJson';
import { Field } from '../../ui/Field';

export const textValue = (value: unknown) => typeof value === 'string' ? value : '';
export const numeric = (value: unknown) => typeof value === 'number' ? value : undefined;

export function patch(raw: unknown, key: string, value: unknown) {
  const next = { ...(isObject(raw) ? raw : {}) };
  if (value === undefined) delete next[key];
  else next[key] = value;
  return Object.keys(next).length ? next : undefined;
}

/** Keep malformed input as text in the draft so publication cannot silently use a previous value. */
export function StructuredField({ label, value, save, list = false, disabled = false }: {
  label: string; value: unknown; save: (value: unknown) => void; list?: boolean; disabled?: boolean;
}) {
  const [pending, setPending] = useState<{ text: string; value: unknown }>();
  const current = pending && Object.is(pending.value, value) ? pending.text : undefined;
  const text = current ?? (typeof value === 'string' ? value : JSON.stringify(value, null, 2) ?? '');
  const valid = value === undefined || (list ? Array.isArray(value) : isObject(value));
  return <Field label={label} error={valid ? undefined : list ? 'Enter a JSON array.' : 'Enter a JSON object.'}>
    <textarea rows={3} spellCheck={false} value={text} disabled={disabled} onChange={event => {
      const raw = event.target.value;
      let next: unknown = raw;
      if (!raw.trim()) next = undefined;
      else {
        try {
          const parsed = parseAuthoringJson(raw);
          if (list ? Array.isArray(parsed) : isObject(parsed)) next = parsed;
        } catch { /* The author can finish the text before publishing. */ }
      }
      setPending({ value: next, text: raw });
      save(next);
    }} />
  </Field>;
}
