import { Check, Globe2, Search, Workflow, Boxes, X } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { Dialog } from './Dialog';
import '../styles/choices.css';

const groups = { workflows: Workflow, namespaces: Boxes, 'time zones': Globe2 };
type Choice = { id: string; name: string };

function normalize(text: string) {
  return text.normalize('NFD').replace(/\p{M}/gu, '').replaceAll('_', ' ').toLowerCase().trim();
}

/** Search the choices the page already offers. The native select remains available for direct selection. */
export function ChoiceSearch({ group, choices, value, onChoose, disabled = false }: {
  group: keyof typeof groups;
  choices: readonly Choice[];
  value: string | undefined;
  onChoose: (value: string) => void;
  disabled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState('');
  const [cursor, setCursor] = useState(0);
  const list = useId();
  const input = useRef<HTMLInputElement>(null);
  const title = `Search ${group}`;
  const Icon = groups[group];
  const query = normalize(text);
  const matches = open ? choices.filter(item => normalize(item.name).includes(query)) : [];
  const active = Math.min(cursor, matches.length - 1);
  const activeId = active < 0 ? undefined : `${list}-${active}`;

  useEffect(() => {
    if (open) input.current?.focus();
  }, [open]);

  useEffect(() => {
    if (activeId) document.getElementById(activeId)?.scrollIntoView?.({ block: 'nearest' });
  }, [activeId]);

  function choose(item: Choice) {
    if (disabled) return;
    setOpen(false);
    onChoose(item.id);
  }

  return <>
    <button type="button" className="choice-search" aria-label={title} title={title} aria-haspopup="dialog"
      disabled={disabled || choices.length === 0}
      onClick={() => {
        setCursor(Math.max(0, choices.findIndex(item => item.id === value)));
        setText('');
        setOpen(true);
      }}>
      <Search size={15} aria-hidden="true" />
    </button>
    {createPortal(
      <Dialog open={open} title={title} onClose={() => setOpen(false)}>
        <div className="choice-browser">
          <div className="choice-query">
            <Search size={17} aria-hidden="true" />
            <input ref={input} role="combobox" aria-label={title} autoComplete="off" spellCheck={false}
              aria-expanded="true" aria-controls={list} aria-autocomplete="list" aria-activedescendant={activeId}
              value={text} placeholder="Type to filter…"
              onChange={event => { setText(event.target.value); setCursor(0); }}
              onKeyDown={event => {
                if (event.nativeEvent.isComposing) return;
                if (event.key === 'Enter') {
                  event.preventDefault();
                  const item = matches[active];
                  if (item) choose(item);
                } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
                  event.preventDefault();
                  if (matches.length) setCursor((active + (event.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length);
                }
              }} />
            <button type="button" aria-label="Close search" onClick={() => setOpen(false)}>
              <X size={17} aria-hidden="true" />
            </button>
          </div>
          <div role="listbox" aria-label={group} id={list}>
            {matches.map((item, index) => (
              <button key={item.id} id={`${list}-${index}`} role="option" type="button" tabIndex={-1}
                aria-selected={item.id === value} data-current={active === index} onClick={() => choose(item)}>
                <Icon size={16} aria-hidden="true" />
                <span>{item.name}</span>
                {item.id === value && <Check size={16} aria-hidden="true" />}
              </button>
            ))}
          </div>
          <div className="choice-footer">
            <span role="status">{matches.length === 0 ? 'No matches' : `${matches.length} of ${choices.length}`}</span>
            <span>↑ ↓ Navigate · Enter Select · Esc Close</span>
          </div>
        </div>
      </Dialog>, document.body,
    )}
  </>;
}
