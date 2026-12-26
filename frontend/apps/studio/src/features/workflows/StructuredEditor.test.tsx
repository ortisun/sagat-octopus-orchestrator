import { screen, within, waitFor } from '@testing-library/react';
import { expect, it } from 'vitest';
import { mountEditor, sampleIr, putsOf } from '../../../test/workflowsHarness';
import type { IrDocument, IrNode } from '../../model/ir';

async function open(nodes: IrNode[], extra = {}, enabled = false) {
  const ir = { ...sampleIr(), nodes, entrypoint: nodes[0]!.id, ...extra };
  const { user, platform } = await mountEditor({ view: 'list', state: { ir }, behaviour: { extra: {
    'GET /version': () => ({ capabilities: enabled ? ['workflow.collection-operators', 'workflow.reset-reapply'] : [] }),
  } } });
  const edit = async (id: string) => user.click(await screen.findByRole('button', { name: `Edit ${id}` }));
  await edit(nodes[0]!.id);
  const saved = () => putsOf(platform).at(-1)?.body.ir as IrDocument;
  return { user, edit, saved, inspector: within(screen.getByRole('complementary', { name: 'Inspector' })) };
}

for (const [type, replacement, action] of [['foreach','forEach','Add a For each here'],['humanApproval','approval','Add an Approval here']] as const) {
  it(`keeps ${type} read-only and moves all incoming links in one edit`, async () => {
    const old = { type, id: 'old', next: 'end', formSchema: { type: 'object' } };
    const { user, inspector, saved } = await open([old, { id: 'one', type: 'activity', next: 'old' }, { id: 'two', type: 'switch', default: 'old', cases: [{ id: 'c', target: 'old' }] }, { id: 'end', type: 'end' }]);
    expect(inspector.getByRole('textbox', { name: 'Id' })).toBeDisabled();
    await user.click(inspector.getByRole('button', { name: action }));
    const target = replacement + '_1';
    await waitFor(() => expect(saved()?.entrypoint).toBe(target));
    expect(saved().nodes[0]).toEqual(old);
    expect(saved().nodes[1]?.next).toBe(target);
    expect(saved().nodes[2]).toMatchObject({ default: target, cases: [{ target }] });
    expect(saved().nodes[4]?.type).toBe(replacement);
    await user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(saved().entrypoint).toBe('old'));
    expect(saved().nodes).toHaveLength(4);
  });
}

it('without_the_operators_capability_the_stage_list_is_read_only_and_kept', async () => {
  const operators = [{ filter: { where: 'element > 1' } }];
  const { user, inspector, saved } = await open([{ type: 'forEach', id: 'loop', operators }]);
  expect(inspector.getByRole('textbox', { name: 'Stage 1 where' })).toBeDisabled();
  await user.type(inspector.getByRole('textbox', { name: 'Items' }), 'input.items');
  await waitFor(() => expect(saved()?.nodes[0]).toMatchObject({ operators, items: 'input.items' }));
});

it('adds, changes and removes a stage on an enabled server', async () => {
  const { user, inspector, saved } = await open([{ type: 'forEach', id: 'loop' }], {}, true);
  const add = await inspector.findByRole('button', { name: 'Add stage' });
  await waitFor(() => expect(add).toBeEnabled());
  await user.click(add);
  await user.selectOptions(inspector.getByRole('combobox', { name: 'Stage 1 operator' }), 'take');
  await waitFor(() => expect(saved()?.nodes[0]?.['operators']).toEqual([{ take: { count: 1 } }]));
  await user.click(inspector.getByRole('button', { name: 'Remove stage 1' }));
  await waitFor(() => expect(saved().nodes[0]).not.toHaveProperty('operators'));
});

it('edits a body without touching its namesake at the root, keeps unknown entries and restores the workflow', async () => {
  const owner = { id: 'loop', type: 'forEach', body: 'line' };
  const root = { id: 'work', type: 'activity', activity: 'root' };
  const body = { entrypoint: 'work', extension: 42, nodes: [
    { id: 'work', type: 'activity', activity: 'inner', next: 'out' },
    { unreadable: true }, { ...root, activity: 'duplicate' },
    { id: 'out', type: 'return', result: 'steps.work.output' },
  ] };
  const { user, edit, inspector, saved } = await open([owner, root], { bodies: { line: body, other: body } });
  await user.click(inspector.getByRole('button', { name: 'Open body line' }));
  await user.click(screen.getByRole('button', { name: 'Add node' }));
  const dialog = within(await screen.findByRole('dialog', { name: 'Add a node' }));
  expect(dialog.getByRole('button', { name: 'Return' })).toBeVisible();
  expect(dialog.queryByRole('button', { name: 'End' })).toBeNull();
  await user.click(dialog.getByRole('button', { name: 'Cancel' }));
  await edit('work');
  const id = inspector.getByRole('textbox', { name: 'Id' });
  await user.clear(id);
  await user.type(id, 'renamed{Enter}');
  await waitFor(() => expect(saved()?.['bodies']).toEqual({ other: body, line: {
    ...body, entrypoint: 'renamed', nodes: [
      { ...body.nodes[0], id: 'renamed' }, ...body.nodes.slice(1, 3),
      { id: 'out', type: 'return', result: 'steps.renamed.output' },
    ],
  } }));
  expect(saved().nodes).toEqual([owner, root]);
  await user.click(screen.getByRole('button', { name: 'Back to workflow' }));
  await edit('work');
  expect(inspector.getByRole('textbox', { name: 'Activity' })).toHaveValue('root');
});

it('creates a body, adds a return and asks once before editing a shared body', async () => {
  const { user, edit, inspector, saved } = await open([{ id: 'a', type: 'while' }, { id: 'b', type: 'repeatUntil', body: 'line' }]);
  await user.type(inspector.getByRole('combobox', { name: 'Body' }), 'line');
  await user.click(inspector.getByRole('button', { name: 'Create body line' }));
  await user.click(screen.getByRole('button', { name: 'Edit shared body' }));
  await user.click(screen.getByRole('button', { name: 'Add node' }));
  await user.click(await screen.findByRole('button', { name: 'Return' }));
  await waitFor(() => expect(saved()?.['bodies']).toMatchObject({ line: { entrypoint: 'return_1', nodes: [{ type: 'return' }] } }));
  await user.click(screen.getByRole('button', { name: 'Back to workflow' }));
  await edit('b');
  await user.click(inspector.getByRole('button', { name: 'Open body line' }));
  expect(screen.getByRole('button', { name: 'Back to workflow' })).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Edit shared body' })).toBeNull();
});
