import { isObject } from './ir';
import type { IrNode } from './ir';

/** What a link between two nodes means; the same words the runtime graph uses. */
export type EdgeKind = 'next' | 'error' | 'true' | 'false' | 'branch' | 'timeout' | 'begin' | 'body' | 'case' | 'default' | 'approve' | 'reject' | 'expire';

export type FieldKind = 'text' | 'integer' | 'duration' | 'boolean' | 'select' | 'expression' | 'tags' | 'retry';

export interface FieldSpec {
  name: string;
  label: string;
  kind: FieldKind;
  required?: boolean;
  options?: readonly string[];
  hint?: string;
  min?: number;
  max?: number;
}

/** A way out of a node: the field of the document that holds the id of the node it leads to. */
export interface HandleSpec {
  field: string;
  edge: EdgeKind;
  label: string;
  /** The field is a list of ids (`branches`). */
  multiple?: boolean;
}

export type Category = 'work' | 'flow' | 'wait' | 'saga' | 'end';

export type GraphScope = 'root' | 'body';

export interface NodeKindSpec {
  scopes: readonly GraphScope[];
  requires?: 'iceberg';
  note: string;
  custom?: readonly string[];
  type: string;
  label: string;
  category: Category;
  description: string;
  /** False for a node the schema accepts and the engine does not run yet (D145, G147). */
  runs: boolean;
  replacement?: 'forEach' | 'approval';
  fields: readonly FieldSpec[];
  handles: readonly HandleSpec[];
  /** A new node of this kind, with the fields the schema requires filled with something valid. */
  make(id: string): IrNode;
}

const NEXT: HandleSpec = { field: 'next', edge: 'next', label: 'Next' };
const ON_ERROR: HandleSpec = { field: 'onError', edge: 'error', label: 'On error' };

function loop(type: 'while' | 'repeatUntil', label: string): NodeKindSpec {
  return {
    type, label, category: 'flow', runs: true, scopes: ['root', 'body'],
    description: type === 'while' ? 'Check the condition before each iteration.' : 'Check the condition after each iteration.',
    note: 'A root loop chain ending at End, with activity bodies.',
    fields: [
      { name: 'condition', label: 'Condition', kind: 'expression', required: true },
      { name: 'body', label: 'Body', kind: 'text', required: true },
      { name: 'initial', label: 'Initial value', kind: 'expression', required: true },
      { name: 'carry', label: 'Carry', kind: 'expression', required: true },
      { name: 'maxIterations', label: 'Maximum iterations', kind: 'integer', min: 1, max: 10000, required: true },
      { name: 'delayMs', label: 'Delay', kind: 'duration' },
      { name: 'timeoutMs', label: 'Timeout', kind: 'duration', required: true },
    ],
    handles: [NEXT, ON_ERROR],
    make: id => ({ id, type, condition: type === 'while' ? 'carry < 1' : 'carry >= 1', body: '', initial: '0', carry: 'bodyResult', maxIterations: 10, timeoutMs: 60000, next: '' }),
  };
}

export function paletteKinds(scope: GraphScope, iceberg: boolean) {
  return NODE_KINDS.filter(kind => kind.runs && kind.scopes.includes(scope) && (!kind.requires || iceberg));
}

/** The node types of the schema, in the order of the palette. */
export const NODE_KINDS: readonly NodeKindSpec[] = [
  {
    type: 'activity',
    scopes: ['root', 'body'],
    note: 'Basic graphs, collection sources and activity chains in bodies.',
    label: 'Step',
    category: 'work',
    description: 'A durable task that a worker of your own runs.',
    runs: true,
    fields: [
      { name: 'activity', label: 'Activity', kind: 'text', required: true, hint: 'The name a worker registers, such as payment.submit.' },
      { name: 'timeoutMs', label: 'Timeout', kind: 'duration', hint: 'The longest one attempt may take.' },
      { name: 'retry', label: 'Retries', kind: 'retry' },
      { name: 'compensateWith', label: 'Compensation activity', kind: 'text', hint: 'Undoes this step when a saga around it compensates.' },
      { name: 'reconcileWith', label: 'Reconciliation activity', kind: 'text', hint: 'Finds out whether this step happened when an attempt ends with an unknown outcome.' },
      { name: 'idempotencyTemplate', label: 'Idempotency key', kind: 'expression', hint: 'For example reserve:${run.id}.' },
      { name: 'secrets', label: 'Secrets', kind: 'tags', hint: 'Names of secrets the worker may read for this step.' },
      { name: 'irreversible', label: 'Cannot be undone', kind: 'boolean' },
      { name: 'highRisk', label: 'High risk', kind: 'boolean', hint: 'An attempt with an unknown outcome is never retried by itself.' },
    ],
    handles: [NEXT, ON_ERROR],
    make: (id) => ({ id, type: 'activity', activity: '' }),
  },
  {
    type: 'database',
    scopes: ['root'],
    note: 'Basic graphs with a managed connection.',
    custom: ['connectionRef', 'operation', 'statement'],
    label: 'Database',
    category: 'work',
    description: 'A parameterized PostgreSQL query or write using a managed connection.',
    runs: true,
    fields: [],
    handles: [NEXT, ON_ERROR],
    make: (id) => ({ id, type: 'database', connectionRef: { name: '' }, operation: 'query', statement: 'SELECT 1::bigint', parameters: [] }),
  },
  {
    type: 'script',
    scopes: ['root', 'body'],
    note: 'Basic graphs with a ready artifact.',
    label: 'Script',
    category: 'work',
    description: 'Code you wrote in the Studio, built and signed by the platform, run in a sandbox.',
    runs: true,
    fields: [
      { name: 'artifactDigest', label: 'Artifact', kind: 'text', required: true, hint: 'The digest of a built version of a script: sha256:…' },
      { name: 'language', label: 'Language', kind: 'select', options: ['typescript', 'python', 'csharp', 'go', 'java'] },
      { name: 'timeoutMs', label: 'Timeout', kind: 'duration' },
      { name: 'retry', label: 'Retries', kind: 'retry' },
      { name: 'compensateWith', label: 'Compensation activity', kind: 'text' },
      { name: 'secrets', label: 'Secrets', kind: 'tags' },
    ],
    handles: [NEXT, ON_ERROR],
    make: (id) => ({ id, type: 'script', artifactDigest: '' }),
  },
  {
    type: 'condition',
    scopes: ['root', 'body'],
    note: 'Basic graphs and collection bodies.',
    label: 'Condition',
    category: 'flow',
    description: 'Takes one way or the other by looking at the data of the run.',
    runs: true,
    fields: [{ name: 'expression', label: 'Expression', kind: 'expression', required: true, hint: 'For example input.amount > 1000.' }],
    handles: [
      { field: 'ifTrue', edge: 'true', label: 'If true' },
      { field: 'ifFalse', edge: 'false', label: 'If false' },
    ],
    make: (id) => ({ id, type: 'condition', expression: 'true', ifTrue: '', ifFalse: '' }),
  },
  {
    type: 'switch',
    scopes: ['root', 'body'],
    note: 'Basic graphs and collection bodies.',
    label: 'Switch',
    category: 'flow',
    description: 'Takes the first matching case, otherwise the default route.',
    runs: true,
    fields: [],
    handles: [
      { field: 'cases', edge: 'case', label: 'Case' },
      { field: 'default', edge: 'default', label: 'Default' },
    ],
    make: (id) => ({ id, type: 'switch', cases: [{ id: 'case_1', when: '', target: '' }], default: '' }),
  },
  {
    type: 'approval',
    scopes: ['root', 'body'],
    note: 'Basic graphs outside collections and loops.',
    custom: ['policy'],
    label: 'Approval',
    category: 'wait',
    description: 'Waits for a decision from an authorized person.',
    runs: true,
    fields: [{ name: 'timeoutMs', label: 'Wait at most', kind: 'duration', required: true }],
    handles: [
      { field: 'onApprove', edge: 'approve', label: 'Approved' },
      { field: 'onReject', edge: 'reject', label: 'Rejected' },
      { field: 'onExpire', edge: 'expire', label: 'Expired' },
      ON_ERROR,
    ],
    make: (id) => ({ id, type: 'approval', timeoutMs: 86_400_000, policy: { roles: [], excludeInitiator: true }, onApprove: '', onReject: '', onExpire: '' }),
  },
  {
    type: 'parallel',
    scopes: ['root', 'body'],
    note: 'Basic graphs outside structured bodies.',
    label: 'Parallel',
    category: 'flow',
    description: 'Runs several branches at once and goes on when they are done (the join).',
    runs: true,
    fields: [{ name: 'join', label: 'Join', kind: 'select', required: true, options: ['all', 'any'], hint: 'All branches, or the first to finish.' }],
    handles: [{ field: 'branches', edge: 'branch', label: 'Branch', multiple: true }, NEXT],
    make: (id) => ({ id, type: 'parallel', join: 'all', branches: [] }),
  },
  {
    type: 'timer',
    scopes: ['root', 'body'],
    note: 'Basic graphs and collection bodies.',
    label: 'Timer',
    category: 'wait',
    description: 'Waits for a delay without holding any process.',
    runs: true,
    fields: [{ name: 'durationMs', label: 'Delay', kind: 'duration', required: true }],
    handles: [NEXT],
    make: (id) => ({ id, type: 'timer', durationMs: 60_000 }),
  },
  {
    type: 'waitEvent',
    scopes: ['root', 'body'],
    note: 'Basic graphs and collection bodies.',
    label: 'Wait for an event',
    category: 'wait',
    description: 'Waits until an event of a type arrives for this run, or the time runs out.',
    runs: true,
    fields: [
      { name: 'eventType', label: 'Event type', kind: 'text', required: true },
      { name: 'correlationExpr', label: 'Correlation', kind: 'expression', required: true, hint: 'Which events are for this run, for example input.orderId.' },
      { name: 'timeoutMs', label: 'Wait at most', kind: 'duration', required: true },
      { name: 'lookbackMs', label: 'Look back', kind: 'duration', hint: 'An event that arrived this long before the wait started also counts.' },
    ],
    handles: [NEXT, { field: 'onTimeout', edge: 'timeout', label: 'On timeout' }],
    make: (id) => ({ id, type: 'waitEvent', eventType: '', correlationExpr: 'input.id', timeoutMs: 300_000 }),
  },
  {
    type: 'child',
    scopes: ['root', 'body'],
    note: 'Basic graphs outside structured bodies.',
    label: 'Child workflow',
    category: 'flow',
    description: 'Starts another workflow and waits for it.',
    runs: true,
    fields: [
      { name: 'workflowId', label: 'Workflow', kind: 'text', required: true, hint: 'The name of the workflow to start.' },
      { name: 'version', label: 'Version', kind: 'integer', min: 1, hint: 'Empty: the active version.' },
      { name: 'input', label: 'Input', kind: 'expression', hint: 'An expression that gives a JSON object.' },
      { name: 'cancelPolicy', label: 'If this run is stopped', kind: 'select', options: ['propagate', 'request_cancel', 'detach'] },
    ],
    handles: [NEXT, ON_ERROR],
    make: (id) => ({ id, type: 'child', workflowId: '' }),
  },
  {
    type: 'saga',
    scopes: ['root', 'body'],
    note: 'Basic graphs outside structured bodies.',
    label: 'Saga',
    category: 'saga',
    description: 'A group of steps that are undone, in reverse order, if one of them fails for good.',
    runs: true,
    fields: [
      { name: 'onCompensationFailure', label: 'If an undo fails', kind: 'select', options: ['manual_review', 'fail'] },
      { name: 'cancelPolicy', label: 'If it is cancelled', kind: 'select', options: ['compensate_completed', 'abort_no_compensation', 'wait_in_flight_then_compensate'] },
    ],
    handles: [{ field: 'begin', edge: 'begin', label: 'First step' }, NEXT],
    make: (id) => ({ id, type: 'saga', begin: '' }),
  },
  {
    type: 'end',
    scopes: ['root'],
    note: 'The last node of a root graph.',
    label: 'End',
    category: 'end',
    description: 'Finishes the run, optionally with an output.',
    runs: true,
    fields: [{ name: 'outputExpr', label: 'Output', kind: 'expression', hint: 'An expression over the data of the run.' }],
    handles: [],
    make: (id) => ({ id, type: 'end' }),
  },
  {
    type: 'forEach', label: 'For each', category: 'flow', runs: true, scopes: ['root', 'body'],
    description: 'Run a body for each item with bounded concurrency.',
    note: 'A root collection chain ending at End.',
    fields: [
      { name: 'items', label: 'Items', kind: 'expression', required: true },
      { name: 'body', label: 'Body', kind: 'text', required: true },
      { name: 'result', label: 'Result', kind: 'expression', required: true },
      { name: 'maxItems', label: 'Maximum items', kind: 'integer', min: 1, max: 10000, required: true },
      { name: 'maxConcurrency', label: 'Maximum concurrency', kind: 'integer', min: 1, max: 256, required: true },
      { name: 'timeoutMs', label: 'Timeout', kind: 'duration' },
    ],
    handles: [NEXT, ON_ERROR],
    make: id => ({ id, type: 'forEach', items: 'input.items', body: '', result: 'bodyResult', maxItems: 100, maxConcurrency: 1, next: '' }),
  },
  loop('while', 'While'),
  loop('repeatUntil', 'Repeat until'),
  {
    type: 'return', label: 'Return', category: 'end', runs: true, scopes: ['body'],
    description: 'Return a result to the owner of this body.', note: 'Exactly one return per body.',
    fields: [{ name: 'result', label: 'Result', kind: 'expression', required: true }],
    handles: [], make: id => ({ id, type: 'return', result: 'input' }),
  },
  {
    type: 'continueAsNew', label: 'Continue as new', category: 'end', runs: true, scopes: ['root'],
    description: 'Continue the workflow in a new run.', note: 'Root workflows with a chain policy.',
    fields: [
      { name: 'input', label: 'Next input', kind: 'expression', required: true },
      { name: 'state', label: 'Next state', kind: 'expression' },
    ],
    handles: [], make: id => ({ id, type: 'continueAsNew', input: 'input' }),
  },
  {
    type: 'icebergWrite', label: 'Iceberg write', category: 'work', runs: true, scopes: ['root'], requires: 'iceberg',
    description: 'Write records into an existing Apache Iceberg table.', note: 'Basic graphs on a server with the Iceberg driver.',
    custom: ['connectionRef', 'table', 'records'],
    fields: [
      { name: 'mode', label: 'Write mode', kind: 'select', options: ['append', 'overwrite', 'upsert'], required: true },
      { name: 'ref', label: 'Branch', kind: 'text' },
      { name: 'ignoreUnknownFields', label: 'Ignore unknown fields', kind: 'boolean' },
      { name: 'compensation', label: 'Compensation', kind: 'select', options: ['revert'] },
    ],
    handles: [NEXT, ON_ERROR],
    make: id => ({ id, type: 'icebergWrite', mode: 'append', connectionRef: { name: '' }, table: { namespace: [], name: '' }, records: { inline: 'input.records' } }),
  },
  {
    type: 'agent',
    scopes: ['root'],
    note: 'Reserved for workflows with an agent runner.',
    label: 'Agent',
    category: 'work',
    description: 'An agent uses a model and the tools declared in the workflow.',
    runs: false,
    custom: ['model', 'instructions', 'prompt'],
    fields: [],
    handles: [NEXT, ON_ERROR],
    make: id => ({
      id, type: 'agent', model: { provider: 'example', id: 'model' },
      instructions: 'Read the request.', prompt: 'Summarize it.',
    }),
  },
  {
    type: 'foreach',
    replacement: 'forEach',
    scopes: ['root'],
    note: 'Legacy node. Replace it to publish.',
    label: 'For each (legacy)',
    category: 'flow',
    description: 'Repeats a step for every item of a list. The platform does not run it yet.',
    runs: false,
    fields: [
      { name: 'collectionExpr', label: 'Collection', kind: 'expression', required: true },
      { name: 'itemKeyExpr', label: 'Item key', kind: 'expression', required: true },
      { name: 'maxItems', label: 'Most items', kind: 'integer', required: true, min: 1, max: 100_000 },
      { name: 'maxConcurrency', label: 'At a time', kind: 'integer', min: 1 },
    ],
    handles: [{ field: 'body', edge: 'body', label: 'Body' }, NEXT],
    make: (id) => ({ id, type: 'foreach', collectionExpr: 'input.items', itemKeyExpr: 'item.id', body: '', maxItems: 100 }),
  },
  {
    type: 'humanApproval',
    replacement: 'approval',
    scopes: ['root'],
    note: 'Legacy node. Replace it to publish.',
    custom: ['formSchema'],
    label: 'Human approval',
    category: 'wait',
    description: 'Waits for a person to approve. The platform does not run it yet.',
    runs: false,
    fields: [
      { name: 'approverPolicy', label: 'Who approves', kind: 'text', required: true },
      { name: 'timeoutMs', label: 'Wait at most', kind: 'duration', required: true },
    ],
    handles: [NEXT, { field: 'onTimeout', edge: 'timeout', label: 'On timeout' }],
    make: (id) => ({ id, type: 'humanApproval', approverPolicy: '', timeoutMs: 86_400_000, formSchema: { type: 'object' } }),
  },
];

const BY_TYPE = new Map(NODE_KINDS.map((kind) => [kind.type, kind]));

export function kindOf(type: string): NodeKindSpec | undefined {
  return BY_TYPE.get(type);
}

/** The ids a node points at, with the field and kind of each link. */
export interface Link {
  from: string;
  to: string;
  kind: EdgeKind;
  field: string;
  /** The position in a list field. */
  index?: number;
}

export function linksOf(node: IrNode): Link[] {
  const spec = kindOf(node.type);
  const handles = spec?.handles ?? [NEXT, ON_ERROR];
  const out: Link[] = [];
  for (const handle of handles) {
    const value = node[handle.field];
    if (handle.edge === 'case' && Array.isArray(value)) {
      value.forEach((item: unknown, index) => {
        const target = isObject(item) ? item['target'] : undefined;
        if (typeof target === 'string' && target !== '') out.push({ from: node.id, to: target, kind: 'case', field: handle.field, index });
      });
    } else if (handle.multiple) {
      if (Array.isArray(value)) {
        value.forEach((target, index) => {
          if (typeof target === 'string' && target !== '') out.push({ from: node.id, to: target, kind: handle.edge, field: handle.field, index });
        });
      }
    } else if (typeof value === 'string' && value !== '') {
      out.push({ from: node.id, to: value, kind: handle.edge, field: handle.field });
    }
  }
  return out;
}
