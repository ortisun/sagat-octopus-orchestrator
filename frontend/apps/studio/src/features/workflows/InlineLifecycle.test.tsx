import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { ALL_PERMISSIONS, NS_ID, mountEditor, putsOf, sampleIr } from '../../../test/workflowsHarness';
import type { EditorInit } from '../scripts/monaco';
import { keys } from '../scripts/queries';
import { DIGEST, OTHER_SCRIPT_ID, SCRIPT_ID, aScript, aSummary, json } from '../scripts/testing';

const models = vi.hoisted(() => [] as { init: EditorInit; dispose: ReturnType<typeof vi.fn> }[]);
vi.mock('../scripts/monaco', () => ({
  createEditor: (_host: HTMLElement, init: EditorInit) => {
    const dispose = vi.fn();
    models.push({ init, dispose });
    return { dispose, setValue: vi.fn(), setReadOnly: vi.fn(), setJsonSchema: vi.fn(), setTabMovesFocus: vi.fn(), focus: vi.fn(), reveal: vi.fn() };
  },
}));

it('discards a refused edit, releases the source and model, then opens a different node by keyboard', async () => {
  const base = `/namespaces/${NS_ID}/scripts`;
  const scripts = [aScript({ namespaceId: NS_ID, id: SCRIPT_ID, name: 'first', source: 'first draft' }),
    aScript({ namespaceId: NS_ID, id: OTHER_SCRIPT_ID, name: 'second', source: 'second draft' })];
  const ir = { ...sampleIr(), entrypoint: 'first', nodes: scripts.map(s => ({ id: s.name, type: 'script', artifactDigest: DIGEST, language: 'typescript' })) };
  const extra: Record<string, () => unknown> = {
    [`GET ${base}`]: () => ({ items: scripts.map(s => aSummary(s)) }),
    [`PATCH ${base}/${SCRIPT_ID}`]: () => json(403, { code: 'FORBIDDEN', message: 'No write permission' }),
  };
  for (const s of scripts) {
    extra[`GET ${base}/${s.id}`] = () => s;
    extra[`GET ${base}/${s.id}/versions`] = () => ({ items: [] });
    extra[`GET ${base}/${s.id}/test-runs`] = () => ({ items: [] });
  }
  const { user, platform, app } = await mountEditor({ view: 'list', state: { ir }, seed: { 'studio.scripts.plainEditor': '0' },
    permissions: [...ALL_PERMISSIONS, 'script:write'], behaviour: { extra } });
  const open = async (i: number) => {
    const s = scripts[i]!;
    await user.click(await screen.findByRole('button', { name: 'Edit ' + s.name }));
    await user.selectOptions(await screen.findByRole('combobox', { name: 'Script' }), await screen.findByRole('option', { name: s.name + ' (typescript)' }));
    const button = screen.getByRole('button', { name: 'Edit script' });
    button.focus();
    await user.keyboard('{Enter}');
    const dialog = await screen.findByRole('dialog', { name: 'Edit ' + s.name });
    await waitFor(() => expect(models.filter(m => m.init.role === 'source')[i]?.init.value).toBe(s.source));
    return { dialog, model: models.filter(m => m.init.role === 'source')[i]! };
  };
  const first = await open(0);
  await user.keyboard('{Alt>}n{/Alt}');
  expect(screen.queryByRole('dialog', { name: 'Add a node' })).toBeNull();
  act(() => first.model.init.onChange('unsaved text'));
  fireEvent(first.dialog, new Event('cancel', { cancelable: true }));
  const discard = await within(first.dialog).findByRole('button', { name: 'Discard local changes and close' });
  expect(first.model.dispose).not.toHaveBeenCalled();
  await user.click(discard);
  await waitFor(() => expect(first.model.dispose).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(app.queries.getQueryData(keys.script(NS_ID, SCRIPT_ID))).toBeUndefined());
  expect(screen.getByRole('button', { name: 'Edit script' })).toHaveFocus();
  const second = await open(1);
  await user.click(within(second.dialog).getByRole('button', { name: 'Close' }));
  await waitFor(() => expect(second.model.dispose).toHaveBeenCalledTimes(1));
  expect(platform.calls.filter(c => c.method === 'PATCH')).toHaveLength(1);
  expect(putsOf(platform)).toHaveLength(0);
});
