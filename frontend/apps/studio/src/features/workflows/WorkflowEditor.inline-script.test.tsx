import { screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ALL_PERMISSIONS, NS_ID, mountEditor, putsOf, sampleIr } from '../../../test/workflowsHarness';
import { SCRIPT_ID, aScript, aSummary } from '../scripts/testing';

vi.mock('../scripts/editorModule', () => ({ loadEditor: () => Promise.reject(new Error('no Monaco in jsdom')) }));

describe('editing the script selected by a workflow node', () => {
  it('opens its real source in an editor and closing without applying preserves the pinned artifact', async () => {
    const digest = `sha256:${'c'.repeat(64)}`;
    const source = 'export default async function (input: { n: number }) {\n  return { double: input.n * 2 };\n}\n';
    const ir = sampleIr();
    ir['nodes'] = (ir['nodes'] as Record<string, unknown>[]).map((node) =>
      node['id'] === 'pay' ? { id: 'pay', type: 'script', artifactDigest: digest, language: 'typescript', next: 'done' } : node,
    );
    const script = aScript({ id: SCRIPT_ID, namespaceId: NS_ID, name: 'normalise', source });
    const extra = {
      [`GET /namespaces/${NS_ID}/scripts`]: () => ({ items: [aSummary({ ...script, sourceBytes: source.length })] }),
      [`GET /namespaces/${NS_ID}/scripts/${SCRIPT_ID}`]: () => script,
      [`GET /namespaces/${NS_ID}/scripts/${SCRIPT_ID}/test-runs`]: () => ({ items: [] }),
      [`PATCH /namespaces/${NS_ID}/scripts/${SCRIPT_ID}`]: (init: RequestInit) => ({ ...script, ...(JSON.parse(init.body as string) as { source: string }), revision: script.revision + 1 }),
      [`GET /namespaces/${NS_ID}/scripts/${SCRIPT_ID}/versions`]: () => ({
        items: [{ id: 'version-7', scriptId: SCRIPT_ID, number: 7, language: 'typescript', status: 'READY', artifactDigest: digest }],
      }),
    };
    const { platform, user } = await mountEditor({
      view: 'list',
      state: { ir },
      permissions: [...ALL_PERMISSIONS, 'script:write'],
      behaviour: { extra },
    });

    await user.click(await screen.findByRole('button', { name: 'Edit pay' }));
    const picker = await screen.findByRole<HTMLSelectElement>('combobox', { name: 'Script' });
    await waitFor(() => expect(within(picker).getByRole('option', { name: 'normalise (typescript)' })).toBeInTheDocument());
    await user.selectOptions(picker, SCRIPT_ID);
    expect(picker).toHaveValue(SCRIPT_ID);
    await user.click(screen.getByRole('button', { name: 'Edit script' }));

    const dialog = await screen.findByRole('dialog', { name: 'Edit normalise' });
    const editor = await within(dialog).findByRole('textbox', { name: 'Source of normalise (TypeScript)' });
    expect(editor).toHaveValue(source);
    await user.type(editor, '// local change');
    await user.click(within(dialog).getByRole('button', { name: 'Close' }));

    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Edit normalise' })).not.toBeInTheDocument());
    expect(screen.getByRole('textbox', { name: 'Artifact' })).toHaveValue(digest);
    expect(platform.calls.some((call) => call.init.method === 'PATCH')).toBe(true);
    expect(putsOf(platform)).toHaveLength(0);
  });
});
