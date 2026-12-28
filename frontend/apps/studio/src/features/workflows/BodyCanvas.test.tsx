import { screen, within, waitFor } from '@testing-library/react';
import { expect, it } from 'vitest';
import { mountEditor, sampleIr, putsOf } from '../../../test/workflowsHarness';
import type { IrDocument, IrNode } from '../../model/ir';

async function open(nodes: IrNode[], extra = {}) {
  const ir = { ...sampleIr(), nodes, entrypoint: nodes[0]!.id, ...extra };
  const { user, platform } = await mountEditor({ view: 'list', state: { ir } });
  const edit = async (id: string) => user.click(await screen.findByRole('button', { name: `Edit ${id}` }));
  await edit(nodes[0]!.id);
  const saved = () => putsOf(platform).at(-1)?.body.ir as IrDocument;
  return { user, edit, saved, inspector: within(screen.getByRole('complementary', { name: 'Inspector' })) };
}

it('a_shared_body_asks_once_before_a_change', async () => {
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

it('a_body_without_its_return_shows_the_problem', async () => {
  const { user, inspector, saved } = await open([{ id: 'each', type: 'forEach', body: 'line' }],
    { bodies: { line: { entrypoint: '', nodes: [] } } });
  await user.click(inspector.getByRole('button', { name: 'Open body line' }));
  const add = async (name: string) => {
    await user.click(screen.getByRole('button', { name: 'Add node' }));
    await user.click(await screen.findByRole('button', { name }));
  };
  await add('Step');
  expect(screen.getByText(/Body line needs exactly one Return/)).toHaveTextContent('Found 0');
  await waitFor(() => expect(saved()?.['bodies']).toMatchObject({ line: { nodes: [{ type: 'activity' }] } }));
  await add('Return');
  expect(screen.queryByText(/Body line needs exactly one Return/)).toBeNull();
  await add('Return');
  expect(screen.getByText(/Body line needs exactly one Return/)).toHaveTextContent('Found 2');
});

it('warns about the default trigger without deleting the declaration', async () => {
  const { user, saved } = await open([{ id: 'each', type: 'forEach' }], { triggers: [{ kind: 'manual' }] });
  expect(screen.getByText(/Remove triggers in workflow settings/)).toBeInTheDocument();
  await user.type(screen.getByRole('combobox', { name: 'Body' }), 'lines');
  await waitFor(() => expect(saved()?.triggers).toEqual([{ kind: 'manual' }]));
});
