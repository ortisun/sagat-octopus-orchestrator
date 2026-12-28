import { screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { keys } from '../scripts/queries';
import { ALL_PERMISSIONS, NS_ID, gate, mountEditor, putsOf, sampleIr } from '../../../test/workflowsHarness';
import { DIGEST, OTHER_SCRIPT_ID, SCRIPT_ID, aScript, aSummary, aVersion, aVersionSummary, json } from '../scripts/testing';

vi.mock('../scripts/editorModule', () => ({ loadEditor: () => Promise.reject(new Error('no Monaco in jsdom')) }));

describe('editing the script selected by a workflow node', () => {
  it('copies only an explicitly selected build and rechecks access after closing the dialog', async () => {
    const ir = sampleIr();
    ir['nodes'] = [{ id: 'pay', type: 'script', artifactDigest: DIGEST, language: 'typescript' }];
    ir['entrypoint'] = 'pay';
    const base = `/namespaces/${NS_ID}/scripts`;
    const first = aSummary({ namespaceId: NS_ID, name: 'first', id: SCRIPT_ID });
    const second = aSummary({ namespaceId: NS_ID, name: 'second', id: OTHER_SCRIPT_ID });
    const route = `${base}/${OTHER_SCRIPT_ID}/versions/4`;
    let allowed = true;
    const { user, platform } = await mountEditor({
      view: 'list', state: { ir }, permissions: [...ALL_PERMISSIONS, 'script:write'],
      behaviour: { extra: {
        [`GET ${base}`]: () => ({ items: [first, second] }),
        [`GET ${base}/${SCRIPT_ID}/versions`]: () => ({ items: [aVersionSummary(4)] }),
        [`GET ${base}/${OTHER_SCRIPT_ID}/versions`]: () => ({ items: [aVersionSummary(4, 'READY', { scriptId: OTHER_SCRIPT_ID })] }),
        [`GET ${route}`]: () => allowed ? aVersion(4, 'READY', { scriptId: OTHER_SCRIPT_ID }) :
          json(403, { code: 'FORBIDDEN', message: 'Source access revoked' }),
      } },
    });
    await user.click(await screen.findByRole('button', { name: 'Edit pay' }));
    const picker = await screen.findByRole('combobox', { name: 'Script' });
    await screen.findByRole('option', { name: 'second (typescript)' });
    expect(picker).toHaveValue('');
    await user.selectOptions(picker, SCRIPT_ID);
    await screen.findByRole('option', { name: 'v4 · typescript' });
    expect(screen.getByRole('combobox', { name: 'Built version' })).toHaveValue('');
    await user.selectOptions(picker, OTHER_SCRIPT_ID);
    const version = await screen.findByRole('option', { name: 'v4 · typescript' });
    await user.selectOptions(screen.getByRole('combobox', { name: 'Built version' }), version);
    await user.click(await screen.findByRole('button', { name: 'Copy version' }));
    const dialog = await screen.findByRole('dialog', { name: 'Copy version' });
    await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    allowed = false;
    await user.click(screen.getByRole('button', { name: 'Copy version' }));
    await screen.findByText(/Source access revoked/);
    expect(screen.queryByRole('dialog', { name: 'Copy version' })).not.toBeInTheDocument();
    expect(platform.calls.filter((c) => c.url.endsWith('/versions/4')).map((c) => c.url)).toEqual([`/v1${route}`, `/v1${route}`]);
    expect(screen.getByRole('textbox', { name: 'Artifact' })).toHaveValue(DIGEST);
  });

  it('waits for a fresh draft, cancels a pending read on close and refuses the wrong origin', async () => {
    const ir = sampleIr();
    ir['nodes'] = [{ id: 'pay', type: 'script', artifactDigest: DIGEST, language: 'typescript' }];
    ir['entrypoint'] = 'pay';
    const draft = aScript({ id: SCRIPT_ID, namespaceId: NS_ID, name: 'monthly' });
    const base = `/namespaces/${NS_ID}/scripts`;
    const hold = gate<void>();
    let signal: AbortSignal | null | undefined;
    let response = draft;
    const { user, app, platform } = await mountEditor({
      view: 'list', state: { ir }, permissions: [...ALL_PERMISSIONS, 'script:write'],
      behaviour: { extra: {
        [`GET ${base}`]: () => ({ items: [aSummary(draft)] }),
        [`GET ${base}/${SCRIPT_ID}`]: () => response,
        [`GET ${base}/${SCRIPT_ID}/versions`]: () => ({ items: [] }),
        [`GET ${base}/${SCRIPT_ID}/test-runs`]: () => ({ items: [] }),
      } },
      wrapFetch: (inner) => async (url, init) => {
        const answer = await inner(url, init);
        if (typeof url === 'string' && url.endsWith(`${base}/${SCRIPT_ID}`)) {
          signal = init?.signal;
          await hold.opened;
        }
        return answer;
      },
    });
    await user.click(await screen.findByRole('button', { name: 'Edit pay' }));
    await screen.findByRole('option', { name: 'monthly (typescript)' });
    await user.selectOptions(screen.getByRole('combobox', { name: 'Script' }), SCRIPT_ID);
    app.queries.setQueryData(keys.script(NS_ID, SCRIPT_ID), { ...draft, source: 'old revision' });
    const edit = () => user.click(screen.getByRole('button', { name: 'Edit script' }));
    await edit();
    await waitFor(() => expect(signal).toBeDefined());
    const dialog = await screen.findByRole('dialog', { name: 'Edit monthly' });
    expect(within(dialog).queryByRole('textbox', { name: /^Source of/ })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(signal?.aborted).toBe(true));
    hold.release();

    for (const wrong of [{ ...draft, id: OTHER_SCRIPT_ID }, { ...draft, namespaceId: OTHER_SCRIPT_ID }]) {
      response = wrong;
      await edit();
      await screen.findByText(/does not match the selected script or namespace/);
      expect(screen.queryByRole('textbox', { name: /^Source of/ })).not.toBeInTheDocument();
      await user.click(screen.getByRole('button', { name: 'Close' }));
    }
    response = { ...draft, source: 'fresh revision', revision: draft.revision + 1 };
    await edit();
    expect(await screen.findByRole('textbox', { name: /^Source of/ })).toHaveValue('fresh revision');
    expect(putsOf(platform)).toHaveLength(0);
  });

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
