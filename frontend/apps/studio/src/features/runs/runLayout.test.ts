import { expect, it } from 'vitest';
import { layoutRun } from './runLayout';
import { layoutNodes } from './canvas';
import type { RuntimeEdge } from '../../api/types';

it('routes a lookup to the right when a sibling occupies the space below', () => {
  const nodes = layoutNodes(['start', 'charge', 'receipt', 'charge~r'], 'full');
  const at = layoutRun(nodes, [
    { from: 'start', to: 'charge', kind: 'true' },
    { from: 'start', to: 'receipt', kind: 'false' },
    { from: 'charge', to: 'charge~r', kind: 'reconcile' },
  ]);
  expect(at.get('charge~r')!.x).toBeGreaterThan(at.get('charge')!.x + nodes[1]!.width);
  expect(at.get('charge~r')!.y).toBe(at.get('charge')!.y);
});

it('pairs compensation and lookup with their owner even when the wire order is alphabetical', () => {
  const nodes = layoutNodes(['charge', 'charge~c', 'charge~r', 'receipt', 'reserve', 'reserve~c', 'saga', 'validate'], 'full');
  const edges: RuntimeEdge[] = [
    { from: 'saga', to: 'receipt', kind: 'next' },
    { from: 'saga', to: 'reserve', kind: 'begin' },
    { from: 'reserve', to: 'charge', kind: 'next' },
    { from: 'validate', to: 'saga', kind: 'next' },
    { from: 'charge~c', to: 'reserve~c', kind: 'compensation' },
    { from: 'charge', to: 'charge~r', kind: 'reconcile' },
  ];
  const at = layoutRun(nodes, edges);
  expect(at.size).toBe(nodes.length);
  expect(at.get('reserve')!.y).toBeLessThan(at.get('receipt')!.y);
  for (const id of ['reserve', 'charge']) {
    expect(at.get(id + '~c')!.x).toBe(at.get(id)!.x);
    expect(at.get(id + '~c')!.y).toBeGreaterThan(at.get('receipt')!.y + nodes[0]!.height);
  }
  expect(at.get('charge~c')!.y).toBe(at.get('reserve~c')!.y);
  expect(at.get('charge~r')!.x).toBe(at.get('charge')!.x);
  expect(at.get('charge~r')!.y).toBeGreaterThan(at.get('charge')!.y + nodes[0]!.height);
  expect(at.get('charge~r')!.y).toBeLessThan(at.get('charge~c')!.y - nodes[0]!.height);
});
