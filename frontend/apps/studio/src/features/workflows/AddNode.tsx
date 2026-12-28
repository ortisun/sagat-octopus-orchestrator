import { useEffect, useId, useRef, useState } from 'react';
import type { DragEvent } from 'react';
import {
  CheckCircle2,
  CircleStop,
  Clock3,
  Code2,
  Database,
  GitFork,
  GitBranch,
  Layers3,
  MessageCircleMore,
  Play,
  Repeat2,
  RotateCw,
  Search,
  ShieldCheck,
  Workflow,
} from 'lucide-react';
import { paletteKinds } from '../../model/registry';
import type { NodeKindSpec } from '../../model/registry';
import { Button } from '../../ui/Button';
import { PALETTE_MIME } from './canvasModel';
import { Modal } from './Modal';

function KindButton({ kind, onPick, draggable }: { kind: NodeKindSpec; onPick: (type: string) => void; draggable: boolean }) {
  const labelId = useId();
  const descId = useId();
  const onDragStart = (event: DragEvent<HTMLButtonElement>) => {
    event.dataTransfer.setData(PALETTE_MIME, kind.type);
    event.dataTransfer.effectAllowed = 'copy';
  };
  return (
    <button
      type="button"
      className="wf-kind"
      data-category={kind.category}
      draggable={draggable}
      onDragStart={draggable ? onDragStart : undefined}
      aria-labelledby={labelId}
      aria-describedby={descId}
      onClick={() => onPick(kind.type)}
    >
      <span className="wf-kind-icon" aria-hidden="true">
        {kind.type === 'activity' ? <Play />
          : kind.type === 'database' || kind.type === 'icebergWrite' ? <Database />
            : kind.type === 'script' ? <Code2 />
              : kind.type === 'condition' ? <GitBranch />
                : kind.type === 'switch' ? <GitFork />
                  : kind.type === 'approval' ? <ShieldCheck />
                    : kind.type === 'parallel' ? <Layers3 />
                      : kind.type === 'timer' ? <Clock3 />
                        : kind.type === 'waitEvent' ? <MessageCircleMore />
                          : kind.type === 'child' || kind.type === 'saga' ? <Workflow />
                            : kind.type === 'forEach' || kind.type === 'foreach' ? <Repeat2 />
                              : kind.type === 'while' || kind.type === 'repeatUntil' || kind.type === 'continueAsNew' ? <RotateCw />
                                : kind.type === 'end' || kind.type === 'return' ? <CircleStop />
                                  : <CheckCircle2 />}
      </span>
      <span id={labelId} className="wf-kind-label">
        {kind.label}
      </span>
      <span id={descId} className="wf-kind-desc">
        {kind.description} {kind.note}
      </span>
    </button>
  );
}

/** Every kind of node, to drag onto the canvas or to press: both add the same node. */
export function Palette({ id, onPick, onDismiss, kinds }: { id?: string; kinds: readonly NodeKindSpec[]; onPick: (type: string) => void; onDismiss?: () => void }) {
  const [query, setQuery] = useState('');
  const panel = useRef<HTMLElement>(null);
  const shown = query === '' ? kinds : kinds.filter((kind) => `${kind.label} ${kind.description} ${kind.note}`.toLowerCase().includes(query.trim().toLowerCase()));
  useEffect(() => {
    if (!onDismiss) return;
    const dismiss = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && panel.current?.contains(document.activeElement)) onDismiss();
    };
    document.addEventListener('keydown', dismiss);
    return () => document.removeEventListener('keydown', dismiss);
  }, [onDismiss]);
  return (
    <section ref={panel} id={id} className="wf-palette" aria-label="Palette">
      <div className="wf-panel-head">
        <div>
          <h2 className="wf-panel-title">Nodes</h2>
          <p className="hint">Drag or press to add</p>
        </div>
        <span className="wf-panel-count" aria-label={`${kinds.length} node kinds`}>{kinds.length}</span>
      </div>
      <label className="wf-palette-search">
        <Search size={14} aria-hidden="true" />
        <span className="visually-hidden">Find a node kind</span>
        <input type="search" value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Find a node" autoComplete="off" />
      </label>
      <ul>
        {shown.map((kind) => (
          <li key={kind.type}>
            <KindButton kind={kind} onPick={onPick} draggable />
          </li>
        ))}
      </ul>
      {shown.length === 0 ? <p className="wf-palette-empty">No node kind matches “{query}”.</p> : null}
    </section>
  );
}

/** The keyboard way to add a node: a menu of the kinds, opened by the button or Alt+N. */
export function AddNodeDialog({ open, where, onClose, onPick, kinds = paletteKinds('root', false) }: { open: boolean; where: string; onClose: () => void; onPick: (type: string) => void; kinds?: readonly NodeKindSpec[] }) {
  return (
    <Modal open={open} title="Add a node" onClose={onClose}>
      <p>{where}</p>
      <ul className="wf-kinds">
        {kinds.filter((kind) => kind.runs).map((kind) => (
          <li key={kind.type}>
            <KindButton
              kind={kind}
              draggable={false}
              onPick={(type) => {
                onClose();
                onPick(type);
              }}
            />
          </li>
        ))}
      </ul>
      <div className="dialog-actions">
        <Button onClick={onClose}>Cancel</Button>
      </div>
    </Modal>
  );
}
