import { InspectorProblems } from './FieldProblems';
import { useQueryClient } from '@tanstack/react-query';
import { useCallback, useContext, useDeferredValue, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import type { FocusEvent } from 'react';
import {
  ArrowDownUp,
  CirclePlus,
  Columns3,
  HelpCircle,
  LayoutDashboard,
  List,
  Maximize2,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Redo2,
  Rocket,
  Save,
  Undo2,
  Workflow as WorkflowIcon,
} from 'lucide-react';
import { isApiError } from '../../api/errors';
import type { Workflow, WorkflowVersion } from '../../api/types';
import { useIceberg } from './useIceberg';
import { useApp, useCan } from '../../app/context';
import { EditError, connect, redirectLinks, removeNode, renameNode, setEntrypoint } from '../../model/edit';
import { moveOrigin, withOrigin } from '../../model/scriptOrigin';
import { advise } from '../../model/advice';
import { bodiesOf, bodyOf, bodyOwners, createBody, editGraph, graphOf } from '../../model/bodies';
import { inBody, nodeIdsOf } from './validationModel';
import { Modal } from './Modal';
import { canonical } from '../../model/ir';
import type { IrDocument } from '../../model/ir';
import { kindOf, paletteKinds } from '../../model/registry';
import type { Direction, Point } from '../../model/layout';
import { Banner } from '../../ui/Banner';
import { useAnnounce } from '../../ui/Announcer';
import { Button } from '../../ui/Button';
import { Tabs } from '../../ui/Tabs';
import { AddNodeDialog, Palette } from './AddNode';
import { canvasMode } from './canvasModel';
import { ConflictDialog } from './ConflictDialog';
import type { CopyResult } from './ConflictDialog';
import { ConnectDialog } from './ConnectDialog';
import { DraftSession } from './draftSession';
import { openDraft, toWire } from './documentIO';
import { KeyboardHelp } from './KeyboardHelp';
import { LeaveGuard } from './LeaveGuard';
import { NodeInspector } from './NodeInspector';
import type { NodeNote } from './NodeInspector';
import { NodesTable } from './NodesTable';
import { copyName, insertNode } from './operations';
import { PublishDialog } from './PublishDialog';
import { TimingsContext } from './timings';
import { useEditorStore } from './useEditorStore';
import { useValidation } from './useValidation';
import { ValidationPanel } from './ValidationPanel';
import type { ValidationPanelHandle } from './ValidationPanel';
import { countsByNode, summaryLine } from './validationModel';
import { readDirection, readPositions, readView, writeDirection, writePositions, writeView } from './viewPrefs';
import type { Positions, ViewMode } from './viewPrefs';
import { VersionsPanel } from './VersionsPanel';
import { WorkflowCanvas } from './WorkflowCanvas';
import type { CanvasApi } from './WorkflowCanvas';
import { WorkflowSettings } from './WorkflowSettings';
import '../../styles/workflows.css';

/** Typing in a field is not a place to undo the document, a click on a card is not typing. */
function isTextTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  return target instanceof HTMLInputElement && !['checkbox', 'radio', 'button', 'submit'].includes(target.type);
}

function errorText(error: unknown): string {
  return isApiError(error) ? error.message : 'Something went wrong.';
}

interface Notice {
  text: string;
  n: number;
}

export function WorkflowEditor({ workflow }: { workflow: Workflow }) {
  const { ep } = useApp();
  const announce = useAnnounce();
  const queries = useQueryClient();
  const timings = useContext(TimingsContext);
  const canWrite = useCan('definition:write');
  const canPublish = useCan('definition:publish');

  const iceberg = useIceberg();

  const [opened] = useState(() => openDraft(workflow.ir));
  const [extras, setExtras] = useState(opened.extras);
  const { store, doc: root, canUndo, canRedo } = useEditorStore(opened.doc);
  const [requested, setRequested] = useState<string>();
  const [confirmBody, setConfirmBody] = useState<string>();
  const confirmed = useRef(new Set<string>());
  const activeBody = requested && bodyOf(root, requested) ? requested : undefined;
  const kinds = useMemo(() => paletteKinds(activeBody === undefined ? 'root' : 'body', iceberg), [iceberg, activeBody]);
  const doc = useMemo(() => graphOf(root, activeBody) ?? root, [root, activeBody]);
  const currentGraph = useCallback(() => graphOf(store.doc(), activeBody) ?? doc, [activeBody, doc, store]);
  const candidate = store.getSnapshot().selectedId;
  const selectedId = candidate && doc.nodes.some(n => n.id === candidate) ? candidate : undefined;
  const wire = useMemo(() => toWire(root, extras), [root, extras]);
  const wireKey = useMemo(() => canonical(wire), [wire]);
  const [draft] = useState(() => new DraftSession({ ep, id: workflow.id, revision: workflow.draftRevision, wire: toWire(opened.doc, opened.extras) }));
  const save = useSyncExternalStore(draft.subscribe, draft.getSnapshot);
  useLayoutEffect(() => {
    draft.update(wire, wireKey);
  }, [draft, wire, wireKey]);

  // ------------------------------------------------------------------ what the checks say
  const report = useValidation(ep, workflow.id, wire, wireKey, timings.validateMs, canWrite);
  const viewReport = useMemo(() => {
    const body = activeBody && bodyOf(root, activeBody);
    return body && report.view ? inBody(report.view, activeBody, nodeIdsOf(body)) : report.view;
  }, [root, activeBody, report.view]);
  const validation = { ...report, view: viewReport };
  const deferred = useDeferredValue(doc);
  const advice = useMemo(() => advise(deferred), [deferred]);
  const problemCounts = useMemo(() => countsByNode(validation.view?.problems ?? []), [validation.view]);
  const adviceCounts = useMemo(() => countsByNode(advice.map((a) => ({ nodeId: a.nodeId }))), [advice]);
  const problems = validation.view?.problems.length ?? 0;
  const warnings = validation.view?.warnings.length ?? 0;
  const summary = summaryLine(problems, warnings, advice.length);

  // ------------------------------------------------------------------ view preferences
  const [view, setView] = useState<ViewMode>(readView);
  const [direction, setDirection] = useState<Direction>(readDirection);
  const [byGraph, setByGraph] = useState(() => new Map<string, Positions>([['', readPositions(workflow.id)]]));
  const manual = useMemo(() => byGraph.get(activeBody ?? '') ?? new Map<string, Point>(), [byGraph, activeBody]);
  const setManual = useCallback((update: Positions | ((old: Positions) => Positions)) => {
    setByGraph(previous => {
      const key = activeBody ?? '';
      const value = typeof update === 'function' ? update(previous.get(key) ?? new Map<string, Point>()) : update;
      return new Map(previous).set(key, value);
    });
  }, [activeBody]);
  const [showAnyway, setShowAnyway] = useState(false);
  const [fitSignal, setFitSignal] = useState(0);
  const mode = canvasMode(doc.nodes.length);
  const showList = view === 'list' || (mode === 'list' && !showAnyway);
  useEffect(() => {
    if (activeBody) return;
    const live = new Set(['', ...doc.nodes.map((n) => n.id)]);
    const kept: Positions = new Map([...manual].filter(([id]) => live.has(id) || id.startsWith('@trigger:')));
    writePositions(workflow.id, kept);
  }, [manual, doc.nodes, workflow.id, activeBody]);

  // ------------------------------------------------------------------ small state
  const [notice, setNotice] = useState<Notice>({ text: '', n: 0 });
  const say = useCallback((text: string) => setNotice((previous) => ({ text, n: previous.n + 1 })), []);
  // What was said about the last change is about that change: it goes away, so it is never read as news later.
  useEffect(() => {
    if (notice.text === '') return;
    const timer = setTimeout(() => setNotice((current) => (current.n === notice.n ? { text: '', n: current.n } : current)), timings.noticeMs ?? 10_000);
    return () => clearTimeout(timer);
  }, [notice, timings.noticeMs]);
  const [addOpen, setAddOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [publishOpen, setPublishOpen] = useState(false);
  const [connectFrom, setConnectFrom] = useState<string | undefined>();
  const [dockOpen, setDockOpen] = useState(true);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [dockTab, setDockTab] = useState('validation');
  const [validationFocus, setValidationFocus] = useState(0);
  const [inspectorFocus, setInspectorFocus] = useState(0);
  const [focusId, setFocusId] = useState<string | undefined>();
  const [dismissedTheirs, setDismissedTheirs] = useState<Workflow | undefined>();
  const [copied, setCopied] = useState<CopyResult | undefined>();
  const [active, setActive] = useState<number | undefined>(workflow.activeVersion?.versionNumber);
  const [published, setPublished] = useState<WorkflowVersion | undefined>();
  const canvasApi = useRef<CanvasApi | null>(null);
  const validationPanel = useRef<ValidationPanelHandle>(null);
  const inspectorHeading = useRef<HTMLHeadingElement>(null);
  const inspectorPanel = useRef<HTMLElement>(null);
  const paletteToggle = useRef<HTMLButtonElement>(null);
  const inspectorToggle = useRef<HTMLButtonElement>(null);
  const tableHeading = useRef<HTMLHeadingElement>(null);

  const switchGraph = useCallback((name?: string) => {
    setRequested(name);
    store.select(undefined);
    setConnectFrom(undefined);
    setFocusId(undefined);
    setFitSignal(n => n + 1);
    setShowAnyway(false);
  }, [store, setConnectFrom, setFocusId, setFitSignal, setShowAnyway]);
  const openBody = (name: string) => {
    if (canWrite && !confirmed.current.has(name) && bodyOwners(store.doc(), name) > 1) setConfirmBody(name);
    else switchGraph(name);
  };
  const bodyNames = Object.keys(bodiesOf(root)).filter(name => bodyOf(root, name));
  const bodyNavigation = {
    names: bodyNames,
    open: openBody,
    create: (name: string) => {
      if (!canWrite) return;
      if (!store.edit(d => createBody(d, name))) return say('This name or body cannot be used. Check the original document.');
      openBody(name);
    },
  };

  const nodeExists = useCallback((id: string) => doc.nodes.some((n) => n.id === id), [doc.nodes]);
  // The card that Tab reaches: the last one visited if it is still there, else the selected one, else where the run starts.
  const rovingId = (() => {
    const there = (id: string | undefined) => id !== undefined && (nodeExists(id) || (id.startsWith('@trigger:') && Number(id.slice(9)) < (doc.triggers ?? []).length));
    if (there(focusId)) return focusId;
    if (there(selectedId)) return selectedId;
    return there(doc.entrypoint) ? doc.entrypoint : doc.nodes[0]?.id;
  })();
  const selectedNode = selectedId === undefined ? undefined : doc.nodes.find((n) => n.id === selectedId);

  useEffect(() => {
    if (inspectorFocus > 0) inspectorHeading.current?.focus();
  }, [inspectorFocus]);
  useEffect(() => {
    if (validationFocus > 0) validationPanel.current?.focus();
  }, [validationFocus]);
  useEffect(() => {
    const closeInspector = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || !inspectorPanel.current?.contains(document.activeElement)) return;
      setInspectorOpen(false);
      requestAnimationFrame(() => inspectorToggle.current?.focus());
    };
    document.addEventListener('keydown', closeInspector);
    return () => document.removeEventListener('keydown', closeInspector);
  }, []);

  // ------------------------------------------------------------------ editing
  /** Runs a change of the document; a refused one changes nothing and says why. Returns the reason, if refused. */
  const apply = useCallback(
    (change: (d: IrDocument) => IrDocument, options?: { key?: string; select?: string | null }): string | undefined => {
      if (!canWrite) return 'You can read this workflow but not change it.';
      try {
        store.edit(whole => editGraph(whole, activeBody, before => {
          const next = change(before);
          let kept: Map<string, IrDocument['nodes'][number]> | undefined;
          for (const node of before.nodes) {
            if (kinds.includes(kindOf(node.type)!)) continue;
            kept ??= new Map(next.nodes.map(n => [n.id, n]));
            const updated = kept.get(node.id);
            if (updated && updated !== node && canonical(updated) !== canonical(node)) {
              throw new EditError('RESERVED_FIELD', 'This edit would change the read-only node ' + node.id + '.');
            }
          }
          return next;
        }), options?.key ? { ...options, key: (activeBody ?? '') + '/' + options.key } : options);
        return undefined;
      } catch (error) {
        if (error instanceof EditError) {
          say(`Not changed. ${error.message}`);
          return error.message;
        }
        throw error;
      }
    },
    [canWrite, store, say, kinds, activeBody],
  );

  const change = useCallback((fn: (d: IrDocument) => IrDocument, key: string) => void apply(fn, { key }), [apply]);

  const placeAt = useCallback((id: string, at: Point | undefined) => {
    if (at) setManual((previous) => new Map(previous).set(id, at));
  }, [setManual]);

  const addNodeOfKind = useCallback(
    (type: string, at?: Point) => {
      if (!kinds.some(kind => kind.type === type)) return;
      const after = !at && selectedNode && kinds.includes(kindOf(selectedNode.type)!) ? selectedNode.id : undefined;
      const inserted = insertNode(currentGraph(), type, after);
      const reason = apply(() => inserted.doc, { select: inserted.id });
      if (reason !== undefined) return;
      const place = at ?? (selectedId === undefined && !showList ? canvasApi.current?.viewportCenter() : undefined);
      placeAt(inserted.id, place);
      say(inserted.note);
    },
    [apply, kinds, placeAt, say, selectedId, selectedNode, showList, currentGraph],
  );

  const deleteNode = useCallback(
    (id: string) => {
      const label = kindOf(currentGraph().nodes.find((n) => n.id === id)?.type ?? '')?.label ?? 'node';
      let cleared = 0;
      let reading = 0;
      const reason = apply(
        (d) => {
          const removed = removeNode(d, id);
          cleared = removed.cleared.length;
          reading = removed.dangling.length;
          return withOrigin(removed.doc, activeBody, id, undefined);
        },
        { select: null },
      );
      if (reason === undefined) {
        const readers = reading > 0 ? ` ${reading === 1 ? 'An expression still reads' : `${reading} expressions still read`} its output: see the advice.` : '';
        say(`Deleted ${label} "${id}"${cleared > 0 ? ` and ${cleared} ${cleared === 1 ? 'link' : 'links'} to it` : ''}.${readers} Undo brings it back.`);
        if (showList) tableHeading.current?.focus();
      }
    },
    [apply, say, showList, currentGraph, activeBody],
  );

  const renameTo = useCallback(
    (from: string, to: string): string | undefined => {
      const reason = apply((d) => moveOrigin(renameNode(d, from, to), activeBody, from, to), { select: to });
      if (reason === undefined) {
        setManual((previous) => {
          const at = previous.get(from);
          if (at === undefined) return previous;
          const next = new Map(previous);
          next.delete(from);
          return next.set(to, at);
        });
        say(`Renamed "${from}" to "${to}". The links to it, and the expressions that read its output, follow.`);
      }
      return reason;
    },
    [apply, say, setManual, activeBody],
  );

  const connectNodes = useCallback(
    (from: string, field: string, to: string): string | undefined => {
      const reason = apply((d) => connect(d, from, field, to));
      if (reason === undefined) {
        const label = kindOf(currentGraph().nodes.find((n) => n.id === from)?.type ?? '')?.handles.find((h) => h.field === field)?.label ?? field;
        say(`Connected "${from}" to "${to}" (${label}).`);
      }
      return reason;
    },
    [apply, say, currentGraph],
  );

  const setFirst = useCallback(
    (id: string) => {
      if (apply((d) => setEntrypoint(d, id)) === undefined) say(`"${id}" is now the first step.`);
    },
    [apply, say],
  );

  const undo = useCallback(() => say(store.undo() ? 'Undone.' : 'Nothing to undo.'), [say, store]);
  const redo = useCallback(() => say(store.redo() ? 'Redone.' : 'Nothing to redo.'), [say, store]);

  const openInspector = useCallback(
    (id: string) => {
      store.select(id);
      setInspectorOpen(true);
      setInspectorFocus((n) => n + 1);
    },
    [store, setInspectorFocus, setInspectorOpen],
  );

  // ------------------------------------------------------------------ saving
  const saveNow = useCallback(async () => {
    if (!canWrite) return;
    if (!draft.getSnapshot().dirty && draft.getSnapshot().phase !== 'failed') {
      announce('Nothing to save.');
      return;
    }
    const outcome = await draft.save();
    const now = draft.getSnapshot();
    if (outcome === 'saved') announce(`Saved. Revision ${now.revision}.`);
    else if (outcome === 'failed') announce(`The draft could not be saved. ${errorText(now.error)}`);
    else if (outcome === 'changing') announce('The draft kept changing while it was saved: the rest is saved with the next save.');
  }, [announce, canWrite, draft]);

  useEffect(() => {
    if (!canWrite || !save.dirty || save.phase === 'saving' || save.phase === 'conflict') return;
    if (save.phase === 'failed' && save.failedKey === save.currentKey) return;
    const timer = setTimeout(() => void draft.save(), timings.autosaveMs);
    return () => clearTimeout(timer);
  }, [canWrite, draft, save.currentKey, save.dirty, save.failedKey, save.phase, timings.autosaveMs]);

  const saveOnLeave = useCallback(() => {
    if (canWrite) void draft.save();
  }, [canWrite, draft]);
  const onBlur = (event: FocusEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget)) saveOnLeave();
  };

  const unsaved = canWrite && (save.dirty || save.phase === 'saving');
  useEffect(() => {
    if (!unsaved) return;
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault();
    };
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [unsaved]);
  useEffect(() => {
    const hidden = () => {
      if (document.visibilityState === 'hidden') saveOnLeave();
    };
    document.addEventListener('visibilitychange', hidden);
    return () => document.removeEventListener('visibilitychange', hidden);
  }, [saveOnLeave]);

  // ------------------------------------------------------------------ conflict
  const theirs = save.phase === 'conflict' ? save.theirs : undefined;
  const takeTheirs = useCallback(() => {
    const snapshot = draft.getSnapshot();
    if (!snapshot.theirs) return;
    const taken = openDraft(snapshot.theirs.ir);
    switchGraph();
    confirmed.current.clear();
    store.reset(taken.doc);
    setExtras(taken.extras);
    draft.adopt(snapshot.theirs, toWire(taken.doc, taken.extras));
    announce(`Took the other draft, revision ${snapshot.theirs.draftRevision}. Your changes were discarded.`);
  }, [announce, draft, store, switchGraph]);
  const keepMine = useCallback(async () => {
    const snapshot = draft.getSnapshot();
    if (!snapshot.theirs) return;
    const outcome = await draft.overwrite(snapshot.theirs);
    if (outcome === 'failed') throw draft.getSnapshot().error;
    if (outcome === 'saved') announce('Saved your version over their draft.');
  }, [announce, draft]);
  const saveCopy = useCallback(async (): Promise<void> => {
    const mine = store.doc();
    const mineWire = toWire(mine, extras);
    let last: unknown;
    for (let attempt = 0; attempt < 5; attempt++) {
      const name = copyName(mine.metadata.name || workflow.name, attempt);
      try {
        const created = await ep.createWorkflow(name, { ...mineWire, metadata: { ...mine.metadata, name } });
        takeTheirs();
        setCopied({ id: created.id, name });
        void queries.invalidateQueries({ queryKey: ['workflows'] });
        return;
      } catch (error) {
        last = error;
        if (!(isApiError(error) && error.code === 'CONFLICT')) throw error;
      }
    }
    throw last;
  }, [ep, extras, queries, store, takeTheirs, workflow.name, setCopied]);

  // ------------------------------------------------------------------ publishing
  const blockedReason = (() => {
    if (problems > 0) return `Publishing is blocked: the platform found ${problems} ${problems === 1 ? 'problem' : 'problems'} in this workflow.`;
    if (!validation.current && validation.phase === 'checking') return 'Publishing waits for the platform to finish checking the workflow.';
    if (save.phase === 'conflict') return 'Publishing is blocked until the conflict with the other draft is resolved.';
    return undefined;
  })();
  const showProblems = useCallback(() => {
    setDockOpen(true);
    setDockTab('validation');
    setValidationFocus((n) => n + 1);
  }, [setDockOpen, setDockTab, setValidationFocus]);
  const onPublishClick = () => {
    if (blockedReason !== undefined) {
      announce(blockedReason);
      if (problems > 0) showProblems();
      return;
    }
    setPublishOpen(true);
  };
  const onPublished = useCallback(
    (version: WorkflowVersion) => {
      setPublishOpen(false);
      setActive(version.versionNumber);
      setPublished(version);
      announce(`Published version ${version.versionNumber}.`);
      void queries.invalidateQueries({ queryKey: ['workflow-versions'] });
      void queries.invalidateQueries({ queryKey: ['workflows'] });
    },
    [announce, queries, setPublished, setPublishOpen, setActive],
  );
  const onPublishConflict = useCallback(
    (other: Workflow) => {
      draft.conflictWith(other);
      setPublishOpen(false);
    },
    [draft, setPublishOpen],
  );
  const closePublish = useCallback(() => setPublishOpen(false), [setPublishOpen]);
  const currentKey = useCallback(() => canonical(toWire(store.doc(), extras)), [extras, store]);

  // ------------------------------------------------------------------ shortcuts
  const shortcutState = useRef({ canWrite, undo, redo, saveNow });
  useEffect(() => {
    shortcutState.current = { canWrite, undo, redo, saveNow };
  });
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target;
      // An open dialog owns the keyboard; the browser keeps focus inside it, and nothing behind it is for now.
      if (document.querySelector('dialog[open]')) return;
      const now = shortcutState.current;
      const mod = event.metaKey || event.ctrlKey;
      const key = event.key.toLowerCase();
      const typing = isTextTarget(target);
      if (mod && !event.altKey && key === 's') {
        event.preventDefault();
        void now.saveNow();
      } else if (event.altKey && !mod && event.code === 'KeyN') {
        if (now.canWrite) {
          event.preventDefault();
          setAddOpen(true);
        }
      } else if (mod && !event.altKey && !typing && now.canWrite && (key === 'z' || key === 'y')) {
        event.preventDefault();
        if (key === 'y' || event.shiftKey) now.redo();
        else now.undo();
      } else if (event.key === '?' && !mod && !event.altKey && !typing) {
        event.preventDefault();
        setHelpOpen(true);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // ------------------------------------------------------------------ announcements nobody else makes
  const notes = useMemo((): NodeNote[] => {
    if (selectedId === undefined) return [];
    return [
      ...(viewReport?.problems ?? []).filter((p) => p.nodeId === selectedId).map((p): NodeNote => ({ kind: 'problem', text: p.message })),
      ...(viewReport?.warnings ?? []).filter((p) => p.nodeId === selectedId).map((p): NodeNote => ({ kind: 'warning', text: p.message })),
      ...advice.filter((a) => a.nodeId === selectedId).map((a): NodeNote => ({ kind: 'advice', text: a.message })),
    ];
  }, [advice, selectedId, viewReport]);

  // ------------------------------------------------------------------ view handlers
  const chooseView = (next: ViewMode) => {
    setView(next);
    if (next === 'canvas') setShowAnyway(true);
    if (!(next === 'canvas' && mode === 'list')) writeView(next);
  };
  const chooseDirection = (next: Direction) => {
    setDirection(next);
    writeDirection(next);
    setManual(new Map());
    setFitSignal((n) => n + 1);
  };
  const relayout = () => {
    setManual(new Map());
    setFitSignal((n) => n + 1);
    say('Cards were laid out again.');
  };
  const onReady = useCallback((api: CanvasApi | null) => {
    canvasApi.current = api;
  }, []);
  const onMoved = useCallback((id: string, at: Point) => setManual((previous) => new Map(previous).set(id, at)), [setManual]);
  const onSelectCard = useCallback((id: string | undefined) => store.select(id), [store]);
  const onOpenTriggers = useCallback(() => {
    store.select(undefined);
    setInspectorOpen(true);
    setInspectorFocus((n) => n + 1);
  }, [store, setInspectorFocus, setInspectorOpen]);
  const onStartAt = useCallback((to: string) => setFirst(to), [setFirst]);
  const onConnectCards = useCallback((from: string, field: string, to: string) => void connectNodes(from, field, to), [connectNodes]);
  const onDropKind = useCallback((type: string, at: Point | undefined) => addNodeOfKind(type, at), [addNodeOfKind]);

  const readOnly = !canWrite;
  const saveLabel = (() => {
    if (readOnly) return { text: 'Read only', shape: '•', state: 'readonly' };
    if (save.phase === 'saving') return { text: 'Saving…', shape: '…', state: 'saving' };
    if (save.phase === 'conflict') return { text: 'Conflict', shape: '!', state: 'conflict' };
    if (save.phase === 'failed') {
      const trace = isApiError(save.error) && save.error.traceId ? ` (trace ${save.error.traceId})` : '';
      return { text: `Could not save${trace}`, shape: '✕', state: 'failed' };
    }
    if (save.dirty) return { text: 'Unsaved changes', shape: '●', state: 'dirty' };
    return { text: `Saved · revision ${save.revision}`, shape: '✓', state: 'saved' };
  })();

  const returns = activeBody ? doc.nodes.filter(n => n.type === 'return').length : 0;
  const triggeredBody = root.triggers !== undefined && root.nodes.some(n => ['forEach', 'while', 'repeatUntil'].includes(n.type));
  const addWhere =
    selectedId !== undefined
      ? `The new node goes after "${selectedId}", in its first free way out.`
      : showList
        ? 'The new node is added at the end of the list; link it from the inspector or with Connect.'
        : 'The new node goes to the middle of the visible canvas.';

  return (
    <div className="wf-editor" onBlur={onBlur} data-testid="editor">
      <div className="wf-head">
        <div className="wf-title-block">
          <span className="wf-eyebrow"><WorkflowIcon size={14} aria-hidden="true" /> Workflow</span>
          <h1>{root.metadata.name || workflow.name}</h1>
        </div>
        {activeBody && <nav className="wf-path" aria-label="Workflow path">
          <Button onClick={() => switchGraph()}>Back to workflow</Button><span aria-hidden="true">/</span> Body <strong>{activeBody}</strong>
        </nav>}
        {bodyNames.length > 0 && <label>Bodies{' '}
          <select value={activeBody ?? ''} onChange={event => event.target.value ? openBody(event.target.value) : switchGraph()}>
            <option value="">Workflow</option>
            {bodyNames.map(name => <option key={name} value={name}>{name}</option>)}
          </select>
        </label>}
        {active !== undefined ? (
          <span className="badge" data-tone="ok">
            <span aria-hidden="true">✓</span>
            <span>Active version {active}</span>
          </span>
        ) : (
          <span className="badge" data-tone="idle">
            <span>Not published</span>
          </span>
        )}
      </div>

      {readOnly ? <Banner tone="info">You can read this workflow but not change it: editing needs the definition:write permission.</Banner> : null}
      {triggeredBody && <Banner tone="warn">Remove triggers in workflow settings before publishing a collection or loop.</Banner>}
      {activeBody && returns !== 1 && <Banner tone="warn">Body {activeBody} needs exactly one Return. Found {returns}.</Banner>}
      {opened.unreadable.length > 0 ? (
        <Banner tone="warn">
          {opened.unreadable.length} {opened.unreadable.length === 1 ? 'entry' : 'entries'} of &quot;nodes&quot; in this draft cannot be read by the Studio (
          {opened.unreadable.slice(0, 5).join(', ')}
          {opened.unreadable.length > 5 ? ', …' : ''}). {opened.unreadable.length === 1 ? 'It is' : 'They are'} kept as {opened.unreadable.length === 1 ? 'it is' : 'they are'} when
          you save, and the platform&apos;s validation says what is wrong.
        </Banner>
      ) : null}
      {published ? (
        <Banner tone="ok">
          {published.created ? `Published version ${published.versionNumber}.` : `This draft is identical to version ${published.versionNumber}, which is active again.`}
          {published.warnings.length > 0 ? ` The platform noted: ${published.warnings.map((w) => w.slice(0, 200)).join(' ')}` : ''}{' '}
          <Button onClick={() => setPublished(undefined)}>Dismiss</Button>
        </Banner>
      ) : null}

      <div className="wf-toolbar" role="group" aria-label="Editor tools">
        <div className="wf-tools wf-tools-primary">
          <div role="group" aria-label="View" className="wf-toggle">
            <Button aria-pressed={!showList} onClick={() => chooseView('canvas')}>
              <LayoutDashboard size={15} aria-hidden="true" /> Canvas
            </Button>
            <Button aria-pressed={showList} onClick={() => chooseView('list')}>
              <List size={15} aria-hidden="true" /> List
            </Button>
          </div>
          {canWrite ? (
            <>
              <Button className="wf-add-node" onClick={() => setAddOpen(true)}><CirclePlus size={15} aria-hidden="true" /> Add node</Button>
              <span className="wf-tool-pair" role="group" aria-label="History">
                <Button className="wf-icon-action" onClick={undo} disabled={!canUndo} aria-keyshortcuts="Control+Z Meta+Z" title="Undo">
                  <Undo2 size={15} aria-hidden="true" /><span className="wf-action-label">Undo</span>
                </Button>
                <Button className="wf-icon-action" onClick={redo} disabled={!canRedo} aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z Control+Y" title="Redo">
                  <Redo2 size={15} aria-hidden="true" /><span className="wf-action-label">Redo</span>
                </Button>
              </span>
            </>
          ) : null}
          {!showList ? (
            <>
              {canWrite ? <Button
                ref={paletteToggle}
                className="wf-icon-action"
                onClick={() => setPaletteOpen((open) => !open)}
                aria-expanded={paletteOpen}
                aria-controls="wf-node-palette"
                aria-label={paletteOpen ? 'Hide node palette' : 'Show node palette'}
                title={paletteOpen ? 'Hide node palette' : 'Show node palette'}
              >
                {paletteOpen ? <PanelLeftClose size={15} aria-hidden="true" /> : <PanelLeftOpen size={15} aria-hidden="true" />}
                <span className="wf-action-label">Nodes</span>
              </Button> : null}
              <Button
                ref={inspectorToggle}
                className="wf-icon-action"
                onClick={() => setInspectorOpen((open) => !open)}
                aria-expanded={inspectorOpen}
                aria-controls="wf-inspector"
                aria-label={inspectorOpen ? 'Hide inspector' : 'Show inspector'}
                title={inspectorOpen ? 'Hide inspector' : 'Show inspector'}
              >
                {inspectorOpen ? <PanelRightClose size={15} aria-hidden="true" /> : <PanelRightOpen size={15} aria-hidden="true" />}
                <span className="wf-action-label">Inspector</span>
              </Button>
              <Button
                className="wf-icon-action"
                onClick={() => chooseDirection(direction === 'LR' ? 'TB' : 'LR')}
                aria-label={`Layout direction: ${direction === 'LR' ? 'left to right' : 'top to bottom'}. Switch to ${direction === 'LR' ? 'top to bottom' : 'left to right'}.`}
                title={direction === 'LR' ? 'Left to right' : 'Top to bottom'}
              >
                {direction === 'LR' ? <Columns3 size={15} aria-hidden="true" /> : <ArrowDownUp size={15} aria-hidden="true" />}
                <span className="wf-action-label">{direction === 'LR' ? 'Left to right' : 'Top to bottom'}</span>
              </Button>
              <Button className="wf-icon-action" onClick={() => canvasApi.current?.fit()} title="Fit workflow"><Maximize2 size={15} aria-hidden="true" /><span className="wf-action-label">Fit workflow</span></Button>
              <Button className="wf-icon-action" onClick={relayout} title="Re-layout canvas"><WorkflowIcon size={15} aria-hidden="true" /><span className="wf-action-label">Re-layout</span></Button>
            </>
          ) : <Button
            ref={inspectorToggle}
            className="wf-icon-action"
            onClick={() => setInspectorOpen((open) => !open)}
            aria-expanded={inspectorOpen}
            aria-controls="wf-inspector"
            aria-label={inspectorOpen ? 'Hide inspector' : 'Show inspector'}
          >
            {inspectorOpen ? <PanelRightClose size={15} aria-hidden="true" /> : <PanelRightOpen size={15} aria-hidden="true" />}
            <span className="wf-action-label">Inspector</span>
          </Button>}
        </div>
        {/* A second group, so that when the bar needs two rows the save and publish controls move together. */}
        <div className="wf-tools wf-tools-save">
          <span role="status" className="wf-summary" data-testid="validation-summary">
            {validation.view ? summary : ''}
          </span>
          <span className="wf-save" data-state={saveLabel.state}>
            <span aria-hidden="true">{saveLabel.shape}</span> <span data-testid="save-state">{saveLabel.text}</span>
          </span>
          {canWrite ? <Button className="wf-icon-action" onClick={() => void saveNow()} title="Save now"><Save size={15} aria-hidden="true" /><span className="wf-action-label">Save now</span></Button> : null}
          {save.phase === 'conflict' && dismissedTheirs === theirs ? <Button onClick={() => setDismissedTheirs(undefined)}>Resolve conflict…</Button> : null}
          <Button onClick={() => setHelpOpen(true)} aria-keyshortcuts="?">
            <HelpCircle size={15} aria-hidden="true" /> <span className="wf-action-label">Keyboard help</span>
          </Button>
          {canPublish ? (
            <>
              <Button
                variant="primary"
                onClick={onPublishClick}
                aria-disabled={blockedReason !== undefined ? true : undefined}
                aria-describedby={blockedReason !== undefined ? 'wf-publish-reason' : undefined}
                title={blockedReason}
              >
                <Rocket size={15} aria-hidden="true" /> Publish…
              </Button>
            </>
          ) : null}
        </div>
      </div>
      {canPublish && blockedReason !== undefined ? (
        <p id="wf-publish-reason" className="wf-publish-reason">
          {blockedReason} {problems > 0 ? <Button onClick={showProblems}>Show the problems</Button> : null}
        </p>
      ) : null}

      <div className="wf-notice" role="status" data-testid="edit-notice">
        <span key={notice.n}>{notice.text}</span>
      </div>

      <div className="wf-body" data-palette={paletteOpen && !showList && canWrite ? 'open' : 'closed'} data-inspector={inspectorOpen ? 'open' : 'closed'}>
        {!showList && canWrite && paletteOpen ? (
          <Palette
            id="wf-node-palette"
            kinds={kinds}
            onPick={(type) => addNodeOfKind(type)}
            onDismiss={() => {
              setPaletteOpen(false);
              requestAnimationFrame(() => paletteToggle.current?.focus());
            }}
          />
        ) : null}
        <div className="wf-main">
          {showList ? (
            <section aria-labelledby="wf-nodes-heading">
              <h2 id="wf-nodes-heading" className="wf-panel-title" ref={tableHeading} tabIndex={-1}>
                Nodes
              </h2>
              {mode === 'list' && !showAnyway ? (
                <Banner tone="warn" title="A large workflow.">
                  This workflow has {doc.nodes.length.toLocaleString()} nodes, more than a canvas draws comfortably, so it opens as a list.{' '}
                  <Button
                    onClick={() => {
                      setShowAnyway(true);
                      setView('canvas');
                    }}
                  >
                    Show the canvas anyway
                  </Button>
                </Banner>
              ) : null}
              <NodesTable
                available={kinds}
                doc={doc}
                selectedId={selectedId}
                problems={problemCounts}
                advice={adviceCounts}
                editable={canWrite}
                caption="Nodes of the workflow"
                onEdit={openInspector}
                onDelete={deleteNode}
                onSetFirst={setFirst}
                onConnect={setConnectFrom}
              />
            </section>
          ) : (
            <>
              {mode === 'simplified' || mode === 'list' ? (
                <Banner tone="info">With {doc.nodes.length.toLocaleString()} nodes the cards are simplified (id and type only). The list view shows everything.</Banner>
              ) : null}
              {doc.nodes.length === 0 ? <p className="wf-empty-hint">This workflow is empty. Use Add node (Alt+N), or drag a kind from the palette onto the canvas.</p> : null}
              <WorkflowCanvas
                available={kinds}
                doc={doc}
                mode={mode === 'full' ? 'full' : 'simplified'}
                direction={direction}
                manual={manual}
                selectedId={selectedId}
                focusId={rovingId}
                problems={problemCounts}
                advice={adviceCounts}
                editable={canWrite}
                fitSignal={fitSignal}
                onReady={onReady}
                onSelect={onSelectCard}
                onOpen={openInspector}
                onFocusCard={setFocusId}
                onMoved={onMoved}
                onConnect={onConnectCards}
                onStartAt={onStartAt}
                onDelete={deleteNode}
                onDropKind={onDropKind}
                onOpenTriggers={onOpenTriggers}
              />
            </>
          )}
        </div>

        {inspectorOpen ? <aside
          id="wf-inspector"
          className="wf-inspector"
          aria-label="Inspector"
          ref={inspectorPanel}
        >
          <InspectorProblems problems={report.current ? viewReport?.problems : undefined} selected={selectedId}>
            {selectedNode ? (
              <NodeInspector
                ref={inspectorHeading}
                doc={doc}
                node={selectedNode}
                disabled={!canWrite}
                notes={notes}
                available={kinds.includes(kindOf(selectedNode.type)!)}
                actions={{ body: activeBody, bodies: bodyNavigation, change, rename: renameTo, setFirst, remove: deleteNode, replaceLegacy: type => {
                  const added = insertNode(currentGraph(), type);
                  apply(() => redirectLinks(added.doc, selectedNode.id, added.id), { select: added.id });
                } }}
              />
            ) : (
              activeBody ? <section><h2 ref={inspectorHeading}>Body {activeBody}</h2>
                <p>Select a node to edit it. A body finishes with one Return.</p>
                {viewReport?.problems.filter(p => p.path === '/bodies/' + activeBody).map((p, index) => <Banner key={index} tone="warn">{p.message}</Banner>)}
              </section> : <WorkflowSettings ref={inspectorHeading} doc={doc} disabled={!canWrite} change={change} />
            )}
          </InspectorProblems>
        </aside> : null}
      </div>

      <section className="wf-dock" aria-label="Checks and versions">
        <div className="wf-dock-head">
          <Button aria-expanded={dockOpen} aria-controls="wf-dock-body" onClick={() => setDockOpen((open) => !open)}>
            Validation and versions
          </Button>
          <span className="hint">
            {validation.phase === 'checking'
              ? validation.view
                ? 'Checking again…'
                : 'Checking with the platform…'
              : validation.phase === 'failed'
                ? 'The platform could not check this just now.'
                : ''}
          </span>
        </div>
        {dockOpen ? (
          <div id="wf-dock-body" className="wf-dock-body">
            <Tabs
              label="Checks and versions"
              selected={dockTab}
              onSelect={setDockTab}
              tabs={[
                {
                  id: 'validation',
                  label: 'Validation',
                  panel: (
                    <ValidationPanel
                      ref={validationPanel}
                      state={validation}
                      advice={advice}
                      exists={nodeExists}
                      onSelectNode={(id) => store.select(id)}
                      checkedSummary={validation.phase === 'off' ? 'The platform checks a workflow for the people who can change it (definition:write). You can read it, so it is not checked for you.' : validation.view ? summary : 'Waiting for the first answer of the platform.'}
                    />
                  ),
                },
                {
                  id: 'versions',
                  label: 'Versions',
                  panel: <VersionsPanel workflowId={workflow.id} activeNumber={active} draftDirty={save.dirty} draftRevision={save.revision} />,
                },
              ]}
            />
          </div>
        ) : null}
      </section>

      <Modal open={confirmBody !== undefined} title="Shared body" onClose={() => setConfirmBody(undefined)}>
        <p>Changes to {confirmBody} affect {confirmBody && bodyOwners(root, confirmBody)} owners in this workflow.</p>
        <Button onClick={() => setConfirmBody(undefined)}>Cancel</Button>
        <Button onClick={() => {
          if (!confirmBody) return;
          confirmed.current.add(confirmBody);
          switchGraph(confirmBody);
          setConfirmBody(undefined);
        }}>Edit shared body</Button>
      </Modal>
      <AddNodeDialog kinds={kinds} open={addOpen} where={addWhere} onClose={() => setAddOpen(false)} onPick={(type) => addNodeOfKind(type)} />
      <KeyboardHelp open={helpOpen} onClose={() => setHelpOpen(false)} />
      <ConnectDialog
        open={connectFrom !== undefined}
        doc={doc}
        from={connectFrom}
        onClose={() => setConnectFrom(undefined)}
        onConnect={(field, to) => (connectFrom === undefined ? undefined : connectNodes(connectFrom, field, to))}
      />
      <PublishDialog
        open={publishOpen}
        ep={ep}
        workflowId={workflow.id}
        session={draft}
        currentKey={currentKey}
        onClose={closePublish}
        onPublished={onPublished}
        onConflict={onPublishConflict}
      />
      <ConflictDialog
        open={copied !== undefined || (theirs !== undefined && dismissedTheirs !== theirs)}
        theirs={theirs}
        copied={copied}
        mine={doc}
        onClose={() => (copied ? setCopied(undefined) : setDismissedTheirs(theirs))}
        onTakeTheirs={takeTheirs}
        onKeepMine={keepMine}
        onSaveCopy={saveCopy}
      />
      <LeaveGuard active={unsaved} onSave={async () => (await draft.save()) === 'saved'} />
    </div>
  );
}
