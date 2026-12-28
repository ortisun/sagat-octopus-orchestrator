import { expect, it } from 'vitest';
import { bodyOf, editGraph, graphOf } from './bodies';
import { renameNode, setField } from './edit';
import { emptyDocument } from './ir';
import { inBody, nodeIdsOf, viewOf } from '../features/workflows/validationModel';

const work = { id: 'same', type: 'activity', activity: 'work', next: 'out' };
const line = { entrypoint: 'same', extension: true, nodes: [work, null, { ...work, note: 'duplicate' }, { id: 'out', type: 'return', result: 'steps.same.output' }] };
const root = { ...emptyDocument('orders'), nodes: [work], entrypoint: 'same', bodies: { line, other: line } };
const renamed = () => editGraph(root, 'line', doc => renameNode(doc, 'same', 'new'));

it('an_edit_inside_a_body_changes_only_that_body', () => {
  const result = editGraph(root, 'line', doc => setField(doc, 'same', 'activity', 'changed'));
  expect(result.nodes).toBe(root.nodes);
  expect(bodyOf(result, 'other')).toBe(line);
  expect(graphOf(result, 'line')?.nodes[0]?.['activity']).toBe('changed');
});
it('a_body_entrypoint_moves_with_its_node', () => {
  const result = renamed();
  expect(result.entrypoint).toBe('same');
  expect(bodyOf(result, 'line')).toMatchObject({ entrypoint: 'new', extension: true });
  expect(graphOf(result, 'line')?.nodes.find(n => n.id === 'out')?.['result']).toBe('steps.new.output');
});
it('an_unreadable_entry_in_a_body_keeps_its_index', () => {
  expect(bodyOf(renamed(), 'line')?.['nodes']).toHaveProperty('1', null);
});
it('a_duplicate_id_entry_in_a_body_keeps_its_index', () => {
  expect(bodyOf(renamed(), 'line')?.['nodes']).toHaveProperty('2', line.nodes[2]);
});
it('uses the submitted positions and links only the active body', () => {
  const paths = ['/bodies/line/nodes/3/result', '/bodies/other/nodes/3', '/nodes/0', '/bodies/line'];
  const view = viewOf({ valid: false, warnings: [], problems: paths.map(path => ({ path, nodeId: 'same', severity: 'error', code: 'EXPRESSION', message: 'Invalid' })) }, ['same']);
  expect(inBody(view, 'line', nodeIdsOf(line)).problems.map(p => p.nodeId)).toEqual(['out', undefined, undefined, undefined]);
});

it('keeps root and body script origins separate across rename, manual edit and deletion', async () => {
  const { withOrigin, moveOrigin, originOf } = await import('./scriptOrigin');
  const value = '7.' + 'a'.repeat(64);
  const scoped = editGraph(withOrigin(root, undefined, 'same', value), 'line', d =>
    withOrigin(d, 'line', 'same', '3.' + 'b'.repeat(64)));
  const moved = editGraph(scoped, 'line', d => moveOrigin(renameNode(d, 'same', 'other'), 'line', 'same', 'other'));
  expect(originOf(moved, undefined, 'same')).toBe(value);
  expect(originOf(moved, 'line', 'same')).toBeUndefined();
  expect(originOf(moved, 'line', 'other')).toBe('3.' + 'b'.repeat(64));
  expect(bodyOf(moved, 'line')).not.toHaveProperty('metadata');
  const erased = editGraph(moved, 'line', d => withOrigin(d, 'line', 'other', undefined));
  expect(erased.metadata.labels).toEqual({ 'studio.script.v1//same': value });
});
