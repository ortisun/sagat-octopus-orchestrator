import { describe, expect, it } from 'vitest';
import approvalBuilders from '../../../../../../tests/contract/sdk-conformance/expected/approval-builders.workflows.json';
import collectionBuilders from '../../../../../../tests/contract/sdk-conformance/expected/collection-builders.workflows.json';
import loopBuilders from '../../../../../../tests/contract/sdk-conformance/expected/loop-builders.workflows.json';
import switchBuilders from '../../../../../../tests/contract/sdk-conformance/expected/switch-builders.workflows.json';
import { renameNode } from '../../model/edit';
import { canonical, findNode } from '../../model/ir';
import { openDraft, toWire } from './documentIO';

const sdkDocuments = [
  ['switch', switchBuilders.canonical.ordered],
  ['approval', approvalBuilders.canonical['role-and-subject']],
  ['loop', loopBuilders.canonical['pre-and-post-test']],
  ['collection', collectionBuilders.canonical['for-each']],
] as const;

function parsed(text: string): Record<string, unknown> {
  return JSON.parse(text) as Record<string, unknown>;
}

describe('SDK workflow documents make a lossless trip through the Studio', () => {
  it.each(sdkDocuments)('opens and writes the canonical %s workflow without changing it', (_name, text) => {
    const original = parsed(text);
    const opened = openDraft(original);

    expect(opened.unreadable).toEqual([]);
    expect(canonical(toWire(opened.doc, opened.extras))).toBe(canonical(original));
  });

  it('returns unreadable entries to their original positions among readable nodes', () => {
    const original = parsed(switchBuilders.canonical.ordered);
    const nodes = [...(original['nodes'] as unknown[])];
    nodes.splice(1, 0, { type: 'activity', note: 'missing id' });
    nodes.splice(4, 0, { id: 'route', type: 'switch', note: 'duplicate id' });
    nodes.splice(6, 0, 'unreadable marker');
    original['nodes'] = nodes;

    const opened = openDraft(original);

    expect(opened.unreadable).toEqual(['/nodes/1', '/nodes/4', '/nodes/6']);
    expect(toWire(opened.doc, opened.extras)).toEqual(original);
  });
});

describe('switch expressions follow a renamed step', () => {
  it('renames a step read by case.when while preserving every other case member', () => {
    const raw = parsed(switchBuilders.canonical.ordered);
    const route = (raw['nodes'] as Array<Record<string, unknown>>)[0] as Record<string, unknown>;
    const cases = route['cases'] as Array<Record<string, unknown>>;
    cases[0] = { ...cases[0], when: 'steps.charge.output.approved' };
    raw['entrypoint'] = 'charge';
    (raw['nodes'] as unknown[]).unshift({ id: 'charge', type: 'activity', activity: 'payment.charge', next: 'route' });
    const opened = openDraft(raw);
    const beforeRoute = structuredClone(findNode(opened.doc, 'route'));

    const renamed = renameNode(opened.doc, 'charge', 'payment');
    const renamedRoute = findNode(renamed, 'route');
    const renamedCases = renamedRoute?.['cases'] as Array<Record<string, unknown>>;

    expect(renamedCases[0]).toEqual({
      ...(beforeRoute?.['cases'] as Array<Record<string, unknown>>)[0],
      when: 'steps.payment.output.approved',
    });
    expect(renamedCases.slice(1)).toEqual((beforeRoute?.['cases'] as unknown[]).slice(1));
    expect(findNode(opened.doc, 'route')).toEqual(beforeRoute);
    expect(canonical(toWire(renamed, opened.extras))).toContain('steps.payment.output.approved');
  });
});
