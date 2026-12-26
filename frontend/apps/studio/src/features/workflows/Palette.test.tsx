import { screen, within } from '@testing-library/react';
import { expect, it } from 'vitest';
import { ALL_PERMISSIONS, mountEditor, NS_ID } from '../../../test/workflowsHarness';

it('a_missing_capability_hides_the_lake_write', async () => {
  const { user } = await mountEditor({ permissions: [...ALL_PERMISSIONS, 'namespace:read'], view: 'list', behaviour: { extra: {
    [`GET /namespaces/${NS_ID}/database-drivers`]: () => ({ items: [{ id: 'postgresql' }] }),
  } } });
  await user.click(await screen.findByRole('button', { name: 'Add node' }));
  const dialog = within(await screen.findByRole('dialog', { name: 'Add a node' }));
  expect(dialog.queryByRole('button', { name: 'Iceberg write' })).toBeNull();
  expect(dialog.queryByRole('button', { name: 'Return' })).toBeNull();
  for (const name of ['While', 'For each', 'Repeat until', 'Continue as new']) expect(dialog.getByRole('button', { name })).toBeInTheDocument();
});
it('offers lake writes when the current namespace has the driver', async () => {
  const { user } = await mountEditor({ permissions: [...ALL_PERMISSIONS, 'namespace:read'], view: 'list', behaviour: { extra: {
    [`GET /namespaces/${NS_ID}/database-drivers`]: () => ({ items: [{ id: 'iceberg' }] }),
  } } });
  await user.click(await screen.findByRole('button', { name: 'Add node' }));
  expect(await screen.findByRole('button', { name: 'Iceberg write' })).toBeInTheDocument();
});

it('keeps existing Iceberg writes read-only without a driver, including their outgoing links', async () => {
  const { user } = await mountEditor({ view: 'list', state: { ir: {
    metadata: { name: 'orders' }, entrypoint: 'lake', nodes: [
      { id: 'lake', type: 'icebergWrite', mode: 'append', next: 'end' },
      { id: 'end', type: 'end' },
    ],
  } } });
  await user.click(await screen.findByRole('button', { name: 'Edit lake' }));
  expect(screen.getByRole('combobox', { name: 'Write mode' })).toBeDisabled();
  expect(screen.getByRole('button', { name: 'Connect lake…' })).toBeDisabled();
  expect(screen.getByTestId('row-lake')).toHaveTextContent('Read only');
});
