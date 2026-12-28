import { cloneElement, useId } from 'react';
import type { ReactElement, ReactNode } from 'react';
import { ValidationMessage } from './ValidationMessage';

/** A label, a control, a hint and an error, tied together for assistive technology. */
export function Field({ label, hint, error, action, children }: { label: string; hint?: string; error?: string | undefined; action?: ReactNode; children: ReactElement<Record<string, unknown>> }) {
  const id = useId();
  const hintId = `${id}-hint`;
  const errorId = `${id}-error`;
  const describedBy = [hint ? hintId : '', error ? errorId : ''].filter(Boolean).join(' ');
  const control = cloneElement(children, { id, 'aria-describedby': describedBy || undefined, 'aria-invalid': error ? true : undefined });
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      {action ? <div className="field-actions">{control}{action}</div> : control}
      {hint ? (
        <span id={hintId} className="hint">
          {hint}
        </span>
      ) : null}
      {error ? <ValidationMessage id={errorId}>{error}</ValidationMessage> : null}
    </div>
  );
}
