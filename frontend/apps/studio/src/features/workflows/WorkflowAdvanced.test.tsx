import { screen, waitFor, within } from '@testing-library/react';
import { expect, it } from 'vitest';
import type { IrDocument } from '../../model/ir';
import { ALL_PERMISSIONS, NS_ID, mountEditor, putsOf, sampleIr } from '../../../test/workflowsHarness';

it('edits workflow limits, chain policy and typed state operations with server capabilities', async () => {
  const { user, platform } = await mountEditor({ view: 'list', behaviour: { extra: {
    'GET /version': () => ({ capabilities: ['workflow.reset-reapply'] }),
  } } });
  await screen.findByRole('heading', { name: 'Workflow settings' });
  await user.click(screen.getByText('Limits and continuation'));
  await user.type(screen.getByRole('textbox', { name: 'Maximum instances' }), '250');
  await user.type(screen.getByRole('textbox', { name: 'Maximum segments' }), '3');
  await user.click(screen.getByText('Declared state'));
  await user.click(screen.getByRole('button', { name: 'Add state' }));
  await user.type(screen.getByRole('textbox', { name: 'Update name' }), 'increment');
  await user.click(screen.getByRole('button', { name: 'Add update' }));
  await user.click(await screen.findByRole('checkbox', { name: 'Reapply increment on reset' }));
  await user.type(screen.getByRole('textbox', { name: 'Query name' }), 'total');
  await user.click(screen.getByRole('button', { name: 'Add query' }));
  await waitFor(() => expect(putsOf(platform).at(-1)?.body.ir).toMatchObject({
    limits: { maxInstances: 250 }, chainPolicy: { maxSegments: 3 },
    state: { updates: { increment: { reapplyOnReset: true } }, queries: { total: { disclosure: 'declared-business-result-v1' } } },
  }));
});

it('keeps a disabled reset option and does not allow accidental removal of its operation', async () => {
  const state = { initial: '0', schema: {}, updates: { increment: { reapplyOnReset: true } } };
  await mountEditor({ view: 'list', state: { ir: { ...sampleIr(), state } }, behaviour: { extra: { 'GET /version': () => ({}) } } });
  await screen.findByRole('heading', { name: 'Workflow settings' });
  const option = screen.getByLabelText('Reapply increment on reset');
  expect(option).toBeChecked();
  expect(option).toBeDisabled();
});

it('offers only active lake connections and stores a typed table reference', async () => {
  const { user, platform } = await mountEditor({ permissions: [...ALL_PERMISSIONS, 'namespace:read'], view: 'list', behaviour: { extra: {
    [`GET /namespaces/${NS_ID}/database-drivers`]: () => ({ items: [{ id: 'iceberg' }] }),
    [`GET /namespaces/${NS_ID}/connections`]: () => ({ items: [
      { name: 'lake', status: 'ACTIVE', config: { driver: 'iceberg' } },
      { name: 'off', status: 'PAUSED', config: { driver: 'iceberg' } },
      { name: 'sql', status: 'ACTIVE', config: { driver: 'postgresql' } },
    ] }),
  } } });
  await user.click(await screen.findByRole('button', { name: 'Add node' }));
  await user.click(await screen.findByRole('button', { name: 'Iceberg write' }));
  const field = await screen.findByRole('combobox', { name: 'Lake connection' });
  await within(field).findByRole('option', { name: 'lake' });
  expect(within(field).queryByRole('option', { name: 'sql' })).toBeNull();
  expect(within(field).queryByRole('option', { name: 'off' })).toBeNull();
  await user.selectOptions(field, 'lake');
  await user.type(screen.getByRole('textbox', { name: 'Table namespace' }), 'sales.eu');
  await user.type(screen.getByRole('textbox', { name: 'Table name' }), 'orders');
  await waitFor(() => expect((putsOf(platform).at(-1)?.body.ir as IrDocument | undefined)?.nodes.at(-1)).toMatchObject({
    connectionRef: { name: 'lake' }, table: { namespace: ['sales','eu'], name: 'orders' },
  }));
});
