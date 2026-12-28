import { ValidationMessage } from './ValidationMessage';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ComponentPropsWithoutRef, KeyboardEvent as ReactKeyboardEvent } from 'react';
import { CalendarDays, ChevronLeft, ChevronRight } from 'lucide-react';
import { createPortal } from 'react-dom';
import { Dialog } from './Dialog';
import '../styles/date-time-picker.css';

type InputProps = Omit<ComponentPropsWithoutRef<'input'>, 'type' | 'onChange'> & {
  onValueChange?: (value: string) => void;
  pickerLabel?: string;
  output?: 'instant' | 'local';
};

type Choice = { day: Date; time: string };

const dayKey = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;

const localTime = (date: Date) => `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;

function choiceFrom(text: string): Choice {
  const parsed = new Date(text);
  const day = Number.isNaN(parsed.getTime()) ? new Date() : parsed;
  return { day: new Date(day.getFullYear(), day.getMonth(), day.getDate()), time: localTime(day) };
}

function daysFor(month: Date): Date[] {
  const first = new Date(month.getFullYear(), month.getMonth(), 1);
  const start = new Date(first);
  start.setDate(1 - first.getDay());
  return Array.from({ length: 42 }, (_, index) => new Date(start.getFullYear(), start.getMonth(), start.getDate() + index));
}

function moveMonth(day: Date, amount: number): Date {
  const target = new Date(day.getFullYear(), day.getMonth() + amount, 1);
  target.setDate(Math.min(day.getDate(), new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate()));
  return target;
}

function instantOf(choice: Choice): string | undefined {
  const match = /^(\d{2}):(\d{2})$/.exec(choice.time);
  if (!match) return undefined;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  const instant = new Date(choice.day.getFullYear(), choice.day.getMonth(), choice.day.getDate(), hour, minute, 0, 0);
  // Some local times do not exist when daylight saving time advances. Never silently move one.
  if (instant.getFullYear() !== choice.day.getFullYear() || instant.getMonth() !== choice.day.getMonth() || instant.getDate() !== choice.day.getDate() || instant.getHours() !== hour || instant.getMinutes() !== minute) return undefined;
  return instant.toISOString();
}

/**
 * A local calendar as an optional companion to an ordinary text field. The field intentionally
 * accepts offsets and UTC instants typed by hand. Calendar choices become UTC only after Apply.
 */
export function DateTimePicker({ value, defaultValue, onValueChange, disabled, pickerLabel, output = 'instant', ...inputProps }: InputProps) {
  const input = useRef<HTMLInputElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const focusDate = useRef<string | undefined>(undefined);
  const controlled = value !== undefined;
  const [open, setOpen] = useState(false);
  const [choice, setChoice] = useState(() => choiceFrom(String(value ?? defaultValue ?? '')));
  const [month, setMonth] = useState(() => new Date(choice.day.getFullYear(), choice.day.getMonth(), 1));
  const [problem, setProblem] = useState<string>();
  const days = useMemo(() => daysFor(month), [month]);
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone || 'local time';

  const currentText = () => (controlled ? String(value ?? '') : input.current?.value ?? String(defaultValue ?? ''));
  const show = () => {
    const next = choiceFrom(currentText());
    setChoice(next);
    setMonth(new Date(next.day.getFullYear(), next.day.getMonth(), 1));
    setProblem(undefined);
    focusDate.current = dayKey(next.day);
    setOpen(true);
  };
  const close = () => {
    setOpen(false);
    setProblem(undefined);
  };
  const apply = () => {
    const next = instantOf(choice);
    if (!next) {
      setProblem('Choose a valid local time. This time may not exist because the clock changes then.');
      return;
    }
    const formatted = output === 'local' ? `${dayKey(choice.day)}T${choice.time}` : next;
    if (controlled) onValueChange?.(formatted);
    else if (input.current) input.current.value = formatted;
    setOpen(false);
    setProblem(undefined);
  };
  const chooseDay = (day: Date, focus = false) => {
    const next = new Date(day.getFullYear(), day.getMonth(), day.getDate());
    if (focus) focusDate.current = dayKey(next);
    setChoice((last) => ({ ...last, day: next }));
    setMonth(new Date(next.getFullYear(), next.getMonth(), 1));
  };
  const dayKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>, day: Date) => {
    let next: Date | undefined;
    if (event.key === 'ArrowLeft') next = new Date(day.getFullYear(), day.getMonth(), day.getDate() - 1);
    if (event.key === 'ArrowRight') next = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 1);
    if (event.key === 'ArrowUp') next = new Date(day.getFullYear(), day.getMonth(), day.getDate() - 7);
    if (event.key === 'ArrowDown') next = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 7);
    if (event.key === 'Home') next = new Date(day.getFullYear(), day.getMonth(), day.getDate() - day.getDay());
    if (event.key === 'End') next = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 6 - day.getDay());
    if (event.key === 'PageUp') next = moveMonth(day, -1);
    if (event.key === 'PageDown') next = moveMonth(day, 1);
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    if (next) {
      event.preventDefault();
      chooseDay(next, true);
    }
  };

  useEffect(() => {
    const key = focusDate.current;
    if (key) {
      focusDate.current = undefined;
      panel.current?.querySelector<HTMLButtonElement>(`[data-date="${key}"]`)?.focus();
    }
  }, [choice.day, month]);
  useEffect(() => {
    const form = input.current?.form;
    if (!form) return;
    const reset = () => {
      setOpen(false);
      setProblem(undefined);
    };
    form.addEventListener('reset', reset);
    return () => form.removeEventListener('reset', reset);
  }, []);

  const selected = dayKey(choice.day);
  const today = dayKey(new Date());
  const activeGridDay = days.some((day) => dayKey(day) === selected) ? selected : dayKey(new Date(month.getFullYear(), month.getMonth(), 1));
  const monthLabel = month.toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
  return (
    <div className="date-time-picker">
      <div className="date-time-entry">
        <input
          {...inputProps}
          ref={input}
          type="text"
          value={value}
          defaultValue={defaultValue}
          onChange={onValueChange ? event => onValueChange(event.target.value) : undefined}
          disabled={disabled}
          autoComplete={inputProps.autoComplete ?? 'off'}
        />
        <button type="button" className="date-time-trigger" aria-label={`Open date and time picker${pickerLabel ? ` for ${pickerLabel}` : ''}`} aria-haspopup="dialog" aria-expanded={open} disabled={disabled} onClick={show}>
          <CalendarDays aria-hidden="true" size={16} strokeWidth={1.8} />
        </button>
      </div>
      {createPortal(
        <Dialog open={open} title="Choose date and time" onClose={close}>
          <div ref={panel} className="date-time-panel">
            <div className="date-time-heading">
              <button type="button" className="date-time-step" aria-label="Previous month" onClick={() => setMonth((last) => new Date(last.getFullYear(), last.getMonth() - 1, 1))}><ChevronLeft aria-hidden="true" size={17} /></button>
              <strong aria-live="polite">{monthLabel}</strong>
              <button type="button" className="date-time-step" aria-label="Next month" onClick={() => setMonth((last) => new Date(last.getFullYear(), last.getMonth() + 1, 1))}><ChevronRight aria-hidden="true" size={17} /></button>
            </div>
            <table className="date-time-calendar" role="grid" aria-label={monthLabel}>
              <thead><tr>{days.slice(0, 7).map(day => <th scope="col" key={day.getDay()}><abbr title={day.toLocaleDateString(undefined, { weekday: 'long' })}>{day.toLocaleDateString(undefined, { weekday: 'short' })}</abbr></th>)}</tr></thead>
              <tbody>
                {Array.from({ length: 6 }, (_, week) => (
                  <tr key={week}>
                    {days.slice(week * 7, week * 7 + 7).map((day) => {
                      const key = dayKey(day);
                      const outside = day.getMonth() !== month.getMonth();
                      return <td key={key} role="gridcell" aria-selected={key === selected}>
                        <button type="button" data-date={key} data-outside={outside || undefined} data-today={key === today || undefined} tabIndex={key === activeGridDay ? 0 : -1} aria-label={day.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' })} onKeyDown={(event) => dayKeyDown(event, day)} onClick={() => chooseDay(day)}>{day.getDate()}</button>
                      </td>;
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="date-time-local">
              <label>Local time<input type="time" step="60" value={choice.time} onChange={(event) => setChoice((last) => ({ ...last, time: event.target.value }))} /></label>
              <span>{zone}</span>
            </div>
            {problem ? <ValidationMessage>{problem}</ValidationMessage> : null}
            <div className="date-time-actions">
              <button type="button" className="btn" onClick={() => {
                const now = new Date();
                setChoice({ day: new Date(now.getFullYear(), now.getMonth(), now.getDate()), time: localTime(now) });
                setMonth(new Date(now.getFullYear(), now.getMonth(), 1));
              }}>Now</button>
              <span />
              <button type="button" className="btn" aria-label="Cancel date and time choice" onClick={close}>Cancel</button>
              <button type="button" className="btn primary" onClick={apply}>Use date and time</button>
            </div>
            <p className="date-time-note">{output === 'local' ? 'The calendar and this filter use your local time.' : 'Calendar choices use your local time and are saved as an exact UTC instant.'}</p>
          </div>
        </Dialog>, document.body,
      )}
    </div>
  );
}
