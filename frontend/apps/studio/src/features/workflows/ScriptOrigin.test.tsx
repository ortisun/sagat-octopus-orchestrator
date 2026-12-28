import type { IrDocument } from '../../model/ir';
import { webcrypto } from 'node:crypto';
import { screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ALL_PERMISSIONS, NS_ID, mountEditor, putsOf, sampleIr } from '../../../test/workflowsHarness';
import { DIGEST, OTHER_SCRIPT_ID, SCRIPT_ID, aSummary, aVersionSummary } from '../scripts/testing';

beforeEach(() => { vi.stubGlobal('crypto', webcrypto); });
afterEach(() => { vi.unstubAllGlobals(); });

const base = `GET /namespaces/${NS_ID}/scripts`;
const one = aSummary({ namespaceId: NS_ID, name: 'original', id: SCRIPT_ID });
const two = aSummary({ namespaceId: NS_ID, name: 'duplicate', id: OTHER_SCRIPT_ID });
const extra = {
  [base]: () => ({ items: [one, two] }),
  [base + '/' + SCRIPT_ID + '/versions']: () => ({ items: [aVersionSummary(4)] }),
  [base + '/' + OTHER_SCRIPT_ID + '/versions']: () => ({ items: [5, 4].map(n => aVersionSummary(n, 'READY', { scriptId: OTHER_SCRIPT_ID })) }),
};

it('restores one authorized script and version across identical builds without reading any source', async () => {
  const ir = { ...sampleIr(), metadata: { name: 'orders', labels: { team: 'ops' } }, entrypoint: 'pay',
    nodes: [{ id: 'pay', type: 'script', artifactDigest: DIGEST, language: 'typescript' }] };
  const open = async (draft: Record<string, unknown>, permissions = ALL_PERMISSIONS, routes = extra) => {
    const view = await mountEditor({ view: 'list', state: { ir: draft }, permissions, behaviour: { extra: routes } });
    await view.user.click(await screen.findByRole('button', { name: 'Edit pay' }));
    return view;
  };
  const script = () => screen.getByRole('combobox', { name: 'Script' });
  const first = await open(ir);
  await screen.findByRole('option', { name: 'duplicate (typescript)' });
  expect(script()).toHaveValue('');
  await first.user.selectOptions(script(), OTHER_SCRIPT_ID);
  await first.user.selectOptions(await screen.findByRole('combobox', { name: 'Built version' }), await screen.findByRole('option', { name: 'v4 · typescript' }));
  await waitFor(() => expect(putsOf(first.platform)).toHaveLength(1));
  const saved = putsOf(first.platform)[0]!.body.ir;
  const labels = (saved as IrDocument).metadata.labels;
  expect(labels?.['team']).toBe('ops');
  expect(labels?.['studio.script.v1//pay']).toMatch(/^4\.[a-f0-9]{64}$/);
  first.unmount();
  const reopened = await open(saved);
  await waitFor(() => expect(script()).toHaveValue(OTHER_SCRIPT_ID));
  await waitFor(() => expect(screen.getByRole('combobox', { name: 'Built version' })).toHaveValue('4'));
  expect(reopened.platform.calls.filter(c => c.url.includes('/scripts/')).map(c => c.url)).toEqual([expect.stringContaining('/' + OTHER_SCRIPT_ID + '/versions?')]);
  expect(putsOf(reopened.platform)).toHaveLength(0);
  reopened.unmount();

  for (const change of [{ language: 'python' }, { artifactDigest: 'sha256:' + 'c'.repeat(64) }]) {
    const changed = await open({ ...saved, nodes: [{ ...ir.nodes[0], ...change }] });
    await screen.findByText(/Choose the source explicitly/);
    expect(script()).toHaveValue('');
    expect(changed.platform.calls.some(c => c.url.includes('/scripts/'))).toBe(false);
    changed.unmount();
  }
  const missing = await open(saved, ALL_PERMISSIONS, { ...extra, [base]: () => ({ items: [one, { ...two, namespaceId: OTHER_SCRIPT_ID }] }) });
  await screen.findByText(/Choose the source explicitly/);
  expect(script()).toHaveValue('');
  expect(missing.platform.calls.some(c => c.url.includes('/scripts/'))).toBe(false);
  missing.unmount();
  const denied = await open(saved, ALL_PERMISSIONS.filter(p => p !== 'script:read'));
  expect(screen.getByText(/needs the script:read permission/)).toBeInTheDocument();
  expect(denied.platform.calls.some(c => c.url.includes('/scripts'))).toBe(false);
});
