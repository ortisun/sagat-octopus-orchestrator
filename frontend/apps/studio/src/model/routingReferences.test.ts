import { describe, expect, it } from 'vitest';
import approvalBuilders from '../../../../../tests/contract/sdk-conformance/expected/approval-builders.workflows.json';
import switchBuilders from '../../../../../tests/contract/sdk-conformance/expected/switch-builders.workflows.json';
import { EditError, orphans, removeNode, renameNode } from './edit';
import { findNode, readDocument } from './ir';
import type { IrDocument, IrNode } from './ir';
import { linksOf } from './registry';

function canonicalDocument(text: string): IrDocument {
  return readDocument(JSON.parse(text)).doc;
}

function node(doc: IrDocument, id: string): IrNode {
  const found = findNode(doc, id);
  if (!found) throw new Error(`the conformance workflow has no node ${id}`);
  return found;
}

describe('the Studio follows switch routes from the SDK conformance document', () => {
  const document = () => canonicalDocument(switchBuilders.canonical.ordered);

  it('counts every ordered case and the default as a graph link, including duplicate destinations', () => {
    const links = linksOf(node(document(), 'route'));

    expect(links).toHaveLength(33);
    expect(links[0]).toEqual({ from: 'route', to: 'positive', kind: 'case', field: 'cases', index: 0 });
    expect(links[1]).toEqual({ from: 'route', to: 'also-positive', kind: 'case', field: 'cases', index: 1 });
    expect(links[31]).toEqual({ from: 'route', to: 'also-positive', kind: 'case', field: 'cases', index: 31 });
    expect(links[32]).toEqual({ from: 'route', to: 'fallback', kind: 'default', field: 'default' });
    expect(links.filter((link) => link.to === 'also-positive')).toHaveLength(31);
    expect(orphans(document())).toEqual([]);
  });

  it('renames every case destination without changing case ids, expressions or their order', () => {
    const original = document();
    const originalRoute = structuredClone(node(original, 'route'));
    const renamed = renameNode(original, 'also-positive', 'shared-positive');
    const renamedRoute = node(renamed, 'route');
    const expectedRoute = structuredClone(originalRoute);
    expectedRoute['cases'] = (expectedRoute['cases'] as Array<Record<string, unknown>>).map((item) => ({
      ...item,
      target: item['target'] === 'also-positive' ? 'shared-positive' : item['target'],
    }));

    expect(renamedRoute).toEqual(expectedRoute);
    expect(linksOf(renamedRoute).filter((link) => link.to === 'shared-positive')).toHaveLength(31);
    expect(node(original, 'route')).toEqual(originalRoute);
  });

  it('renames the default destination and preserves all ordered cases', () => {
    const original = document();
    const originalRoute = structuredClone(node(original, 'route'));
    const renamed = renameNode(original, 'fallback', 'otherwise');

    expect(node(renamed, 'route')).toEqual({ ...originalRoute, default: 'otherwise' });
    expect(node(original, 'route')).toEqual(originalRoute);
    expect(orphans(renamed)).toEqual([]);
  });

  it.each(['positive', 'fallback'])('refuses to delete required switch destination %s', (target) => {
    expect(() => removeNode(document(), target)).toThrow(EditError);
  });
});

describe('the Studio follows approval routes from the SDK conformance document', () => {
  const document = () => canonicalDocument(approvalBuilders.canonical['role-and-subject']);

  it('counts approve, reject and expiry as graph links', () => {
    expect(linksOf(node(document(), 'review'))).toEqual([
      { from: 'review', to: 'approved', kind: 'approve', field: 'onApprove' },
      { from: 'review', to: 'rejected', kind: 'reject', field: 'onReject' },
      { from: 'review', to: 'expired', kind: 'expire', field: 'onExpire' },
    ]);
    expect(orphans(document())).toEqual([]);
  });

  it.each([
    ['approved', 'accepted', 'onApprove'],
    ['rejected', 'declined', 'onReject'],
    ['expired', 'timed-out', 'onExpire'],
  ] as const)('renames %s through the %s route and preserves the approval policy', (from, to, field) => {
    const original = document();
    const originalReview = structuredClone(node(original, 'review'));
    const renamed = renameNode(original, from, to);

    expect(node(renamed, 'review')).toEqual({ ...originalReview, [field]: to });
    expect(node(original, 'review')).toEqual(originalReview);
    expect(orphans(renamed)).toEqual([]);
  });

  it.each(['approved', 'rejected', 'expired'])('refuses to delete required approval destination %s', (target) => {
    expect(() => removeNode(document(), target)).toThrow(EditError);
  });
});
