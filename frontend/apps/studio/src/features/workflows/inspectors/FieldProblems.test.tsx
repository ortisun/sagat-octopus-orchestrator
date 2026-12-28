import { screen, within } from '@testing-library/react';
import { it, expect } from 'vitest';
import { ALL_PERMISSIONS, mountEditor, NS_ID, sampleIr } from '../../../../test/workflowsHarness';

function validate(...paths: string[]) {
  return { valid: false, problems: paths.map(path => ({
    severity: 'error', path, code: 'SCHEMA', message: 'Check ' + path,
  })), warnings: [] };
}

const cases = [
  ['Switch', 'Case 1 condition', 'cases/0/when', 'input.x'],
  ['Approval', 'operator', 'policy/roles', ''],
  ['For each', 'Items', 'items', 'input.orders'],
  ['While', 'Condition', 'condition', 'true'],
  ['Repeat until', 'Carry', 'carry', 'bodyResult.done'],
  ['Continue as new', 'Next input', 'input', 'input.next'],
  ['Iceberg write', 'Table name', 'table/name', 'orders'],
  ['Return', 'Result', 'result', 'item'],
] as const;

for (const [name, label, field, value] of cases) {
  it('shows the platform problem beside the edited field of ' + name, async () => {
    const body = name === 'Return';
    const path = (body ? '/bodies/line' : '') + '/nodes/0/' + field;
    const ir = { ...sampleIr(), entrypoint: '', nodes: [], ...(body ? { bodies: { line: { entrypoint: '', nodes: [] } } } : {}) };
    const { user } = await mountEditor({ view: 'list', state: { ir }, permissions: [...ALL_PERMISSIONS, 'namespace:read'],
      behaviour: { validate: () => validate(path), extra: {
        [`GET /namespaces/${NS_ID}/database-drivers`]: () => ({ items: [{ id: 'iceberg' }] }),
        [`GET /namespaces/${NS_ID}/connections`]: () => ({ items: [] }),
      } } });
    if (body) await user.selectOptions(await screen.findByRole('combobox', { name: 'Bodies' }), 'line');
    await user.click(await screen.findByRole('button', { name: 'Add node' }));
    await user.click(await screen.findByRole('button', { name }));
    const panel = within(screen.getByRole('complementary', { name: 'Inspector' }));
    const control = panel.getByLabelText(label);
    if (value) {
      await user.clear(control);
      await user.type(control, value);
    } else await user.click(control);
    expect(await panel.findByRole('list', { name: 'Problems at ' + field.split('/')[0] })).toHaveTextContent('Check ' + path);
  });
}

it('shows nested workflow errors at the schema, state, limits and chain policy fields', async () => {
  const fields = ['inputSchema', 'state/initial', 'limits/maxDepth', 'chainPolicy/maxSegments'];
  await mountEditor({ view: 'list', state: { ir: { ...sampleIr(), state: { initial: 'input', schema: {} } } },
    behaviour: { validate: () => validate('/inputSchema/properties/count', '/state/initial', '/limits/maxDepth', '/chainPolicy/maxSegments') } });
  await screen.findByRole('heading', { name: 'Workflow settings' });
  for (const label of ['Limits and continuation', 'Declared state']) screen.getByText(label).click();
  const panel = within(screen.getByRole('complementary', { name: 'Inspector' }));
  for (const field of fields) expect(await panel.findByRole('list', { name: 'Problems at ' + field })).toHaveTextContent('Check /' + field);
});
