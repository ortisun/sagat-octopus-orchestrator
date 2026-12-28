import {
  Activity,
  Boxes,
  CircleHelp,
  CircleStop,
  Clock3,
  Code2,
  Database,
  GitBranch,
  Layers3,
  Play,
  Repeat2,
  RotateCcw,
  Search,
  ShieldCheck,
  Webhook,
  Workflow,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';

export type GraphNodeKind =
  | 'activity'
  | 'approval'
  | 'branch'
  | 'child'
  | 'collection'
  | 'compensation'
  | 'database'
  | 'end'
  | 'lookup'
  | 'loop'
  | 'saga'
  | 'script'
  | 'start'
  | 'timer'
  | 'unknown'
  | 'wait';

const ICONS: Record<GraphNodeKind, LucideIcon> = {
  activity: Activity,
  approval: ShieldCheck,
  branch: GitBranch,
  child: Workflow,
  collection: Layers3,
  compensation: RotateCcw,
  database: Database,
  end: CircleStop,
  lookup: Search,
  loop: Repeat2,
  saga: Boxes,
  script: Code2,
  start: Play,
  timer: Clock3,
  unknown: CircleHelp,
  wait: Webhook,
};

export function graphNodeKind(type: string, variant: 'forward' | 'undo' | 'lookup' = 'forward'): GraphNodeKind {
  if (variant === 'undo') return 'compensation';
  if (variant === 'lookup') return 'lookup';
  switch (type.toLowerCase()) {
    case 'activity':
    case 'step':
      return 'activity';
    case 'humanapproval':
    case 'approval':
      return 'approval';
    case 'condition':
    case 'switch':
    case 'parallel':
      return 'branch';
    case 'child':
    case 'continueasnew':
      return 'child';
    case 'foreach':
    case 'map':
    case 'filter':
    case 'reduce':
      return 'collection';
    case 'database':
    case 'icebergwrite':
      return 'database';
    case 'end':
    case 'return':
      return 'end';
    case 'while':
    case 'repeatuntil':
      return 'loop';
    case 'saga':
      return 'saga';
    case 'script':
      return 'script';
    case 'start':
    case 'manual':
      return 'start';
    case 'timer':
    case 'cron':
      return 'timer';
    case 'waitevent':
    case 'webhook':
    case 'message':
      return 'wait';
    default:
      return 'unknown';
  }
}

export function GraphKindIcon({ type, variant = 'forward' }: { type: string; variant?: 'forward' | 'undo' | 'lookup' }) {
  const kind = graphNodeKind(type, variant);
  const Icon = ICONS[kind];
  return (
    <span className="graph-kind-icon" data-node-kind={kind} aria-hidden="true">
      <Icon size={17} strokeWidth={2} />
    </span>
  );
}
