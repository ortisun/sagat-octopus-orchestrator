import { ActivityFailure, workflow, readActivity, replaceActivity, reconnectStep, repinScript, type Json } from '@sagat-octopus-orchestrator/sdk';
import { startWorker } from '../support/worker';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { env } from '../support/env';
import { Api } from '../support/platform';
import { failOnBrowserErrors, goTo, signIn } from '../support/studio';

test.use({ viewport: { width: 1440, height: 900 } });

const SOURCE = 'export default async function handler(input: { n: number }) {\n  return { double: input.n * 2 };\n}\n';

async function typeInto(page: Page, label: string | RegExp, text: string): Promise<void> {
  const box = page.getByRole('textbox', { name: label });
  await box.fill(text);
}

test('US02 a developer edits the code of a node, tries it in the sandbox, publishes a version and uses it in a workflow that is only publishable because the code was built', async ({ page }) => {
  test.setTimeout(240_000);
  const problems = failOnBrowserErrors(page);
  const api = new Api('developer');
  await signIn(page, env.tokens.developer);

  // A script: the editor is Monaco under the page's policy; the plain text box is the way for anyone who cannot use it.
  await page.getByRole('link', { name: 'Scripts' }).click();
  await page.getByRole('button', { name: 'New script' }).click();
  await page.getByRole('dialog').getByRole('textbox', { name: 'Name' }).fill('double-it');
  await page.getByRole('dialog').getByRole('button', { name: 'Create script' }).click();
  await page.waitForURL(/\/scripts\/[0-9a-f-]{36}$/);
  await expect(page.getByRole('heading', { name: 'double-it', level: 1 })).toBeVisible();
  await expect(page.getByRole('textbox', { name: /^Source of double-it/ })).toBeAttached({ timeout: 30_000 });

  await page.getByRole('region', { name: 'Source' }).getByRole('button', { name: 'Use a plain text box' }).click();
  await typeInto(page, /^Source of double-it/, SOURCE);
  await expect(page.getByText('All changes saved.')).toBeVisible({ timeout: 20_000 });

  // Not tried yet: the page says so, and does not claim a result it does not have.
  await expect(page.getByText('This draft has not been tried in the sandbox.')).toBeVisible();
  await page.getByRole('tabpanel', { name: 'Try it in the sandbox' }).getByRole('button', { name: 'Use a plain text box' }).click();
  await typeInto(page, 'Test input (JSON)', '{"n": 21}');
  await page.getByRole('button', { name: 'Run in the sandbox' }).click();
  const result = page.getByTestId('test-result');
  await expect(result).toContainText('Succeeded', { timeout: 120_000 });
  await expect(result).toContainText('"double": 42');

  // Publish a version; the platform builds it; the page shows the artifact digest a workflow pins.
  await page.getByRole('button', { name: 'Publish version…' }).click();
  await page.getByRole('dialog').getByRole('button', { name: /^Publish/ }).last().click();
  const digest = await page.getByText(/sha256:[0-9a-f]{64}/).first().innerText({ timeout: 180_000 });
  expect(digest.replace(/\s+/g, '')).toMatch(/^sha256:[0-9a-f]{64}$/);
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).click();

  // A workflow with a script node: it can be published because the code was built. The picker offers the version.
  await page.getByRole('link', { name: 'Workflows' }).click();
  await page.getByRole('button', { name: 'New workflow' }).click();
  await page.getByRole('dialog').getByRole('textbox', { name: 'Name' }).fill('scripted-flow');
  await page.getByRole('dialog').getByRole('button', { name: 'Create workflow' }).click();
  await page.waitForURL(/\/workflows\/[0-9a-f-]{36}$/);
  const id = page.url().split('/').pop() as string;
  await page.getByRole('button', { name: 'Add node' }).click();
  await page.getByRole('dialog', { name: 'Add a node' }).getByRole('button', { name: 'Script', exact: true }).click();
  await expect(page.getByRole('complementary', { name: 'Inspector' }).getByRole('heading', { level: 2 })).toContainText('Script');
  const inspector = page.getByRole('complementary', { name: 'Inspector' });

  // A digest nobody built is a problem on its node, in the platform's words, and publishing is blocked.
  await inspector.getByRole('textbox', { name: 'Artifact' }).fill(`sha256:${'a'.repeat(64)}`);
  await addEnd(page);
  await expect(page.getByRole('region', { name: 'Validation' })).toContainText('UNKNOWN_SCRIPT', { timeout: 30_000 });
  await expect(page.getByRole('button', { name: 'Publish…' })).toBeDisabled();

  // The picker offers what was built, and the node pins exactly that digest.
  await page.getByRole('button', { name: 'List' }).click();
  await page.getByRole('button', { name: 'Edit script_1' }).click();
  await inspector.getByRole('combobox', { name: 'Script', exact: true }).selectOption({ label: 'double-it (typescript)' });
  await inspector.getByRole('combobox', { name: 'Built version' }).selectOption({ label: 'v1 · typescript' });
  await expect(inspector.getByRole('textbox', { name: 'Artifact' })).toHaveValue(digest.replace(/\s+/g, ''), { timeout: 20_000 });
  await expect(page.getByTestId('validation-summary')).toContainText('0 problems', { timeout: 30_000 });

  // Copy and edit inside the inspector. Applying a ready build is a separate action.
  await inspector.getByRole('button', { name: 'Copy version' }).click();
  const copy = page.getByRole('dialog', { name: 'Copy version' });
  await copy.getByRole('textbox', { name: 'Name' }).fill('triple-it');
  await copy.getByRole('button', { name: 'Create script' }).click();
  const inline = page.getByRole('dialog', { name: 'Edit triple-it' });
  const code = inline.getByRole('textbox', { name: /^Source of triple-it/ });
  await expect(code).toBeAttached({ timeout: 30_000 });
  const plain = inline.getByRole('region', { name: 'Source' }).getByRole('button', { name: 'Use a plain text box' });
  if (await plain.isVisible()) await plain.click();
  await expect(code).toHaveValue(SOURCE);
  await code.fill(SOURCE.replace('double: input.n * 2', 'triple: input.n * 3'));
  await inline.getByRole('button', { name: 'Run in the sandbox' }).click();
  await expect(inline.getByTestId('test-result')).toContainText('"triple": 63', { timeout: 120_000 });
  await inline.getByRole('button', { name: 'Publish version…' }).click();
  const build = page.getByRole('dialog', { name: 'Publish a version' });
  await build.getByRole('button', { name: /^Publish/ }).last().click();
  const next = (await build.locator('code.digest').innerText({ timeout: 120_000 })).replace(/\s+/g, '');
  expect(next).not.toBe(digest.replace(/\s+/g, ''));
  await expect(inspector.getByLabel('Artifact', { exact: true })).toHaveValue(digest.replace(/\s+/g, ''));
  await build.getByRole('button', { name: 'Use this version' }).click();
  await expect(inspector.getByRole('textbox', { name: 'Artifact' })).toHaveValue(next);
  await expect(inspector.getByRole('combobox', { name: 'Script', exact: true }).locator('option:checked')).toHaveText('triple-it (typescript)');
  await expect(inspector.getByRole('combobox', { name: 'Built version' })).toHaveValue('1');
  await expect(page.getByTestId('validation-summary')).toContainText('0 problems', { timeout: 30_000 });

  await expect(page.getByText(/Saved · revision \d+/).first()).toBeVisible({ timeout: 20_000 });
  // A reload drops the in-memory token. Authenticate again to start with an empty query cache.
  await page.reload();
  await signIn(page, env.tokens.developer);
  await goTo(page, `/workflows/${id}`);
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await page.getByRole('button', { name: 'Edit script_1' }).click();
  await expect(inspector.getByRole('combobox', { name: 'Script', exact: true }).locator('option:checked')).toHaveText('triple-it (typescript)');
  await expect(inspector.getByRole('combobox', { name: 'Built version' })).toHaveValue('1');
  await expect(inspector.getByRole('textbox', { name: 'Artifact' })).toHaveValue(next);

  // Publishing works, and what the platform stored pins the digest of the code that was built.
  await page.getByRole('button', { name: 'Publish…' }).click();
  await page.getByRole('dialog', { name: 'Publish workflow' }).getByRole('button', { name: 'Publish', exact: true }).click();
  await expect(page.getByText('Published version 1.').first()).toBeVisible();
  const stored = (await api.call<{ ir: { nodes: Array<{ type: string; artifactDigest?: string }> } }>('GET', `/workflows/${id}`, undefined, 200)).body;
  expect(stored.ir.nodes.find((n) => n.type === 'script')?.artifactDigest).toBe(next);
  await twoVersions(page, digest.replace(/\s+/g, ''), next);
  expect(problems).toEqual([]);
});

async function addEnd(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Add node' }).click();
  await page.getByRole('dialog', { name: 'Add a node' }).getByRole('button', { name: 'End', exact: true }).click();
}

async function twoVersions(page: Page, original: string, replacement: string) {
  const api = new Api();
  const name = 'order-pin-journey';
  const document = workflow(name)
    .switch('route', [{ id: 'accepted', when: 'input.accepted', target: 'hold' }], 'done')
    .step('hold', 'order.preview')
    .script('calculate', original, { language: 'typescript' })
    .end('done').build();
  const created = await api.call<{ id: string }>('POST', '/workflows', { name, ir: document }, 201);
  const id = created.body.id;
  await goTo(page, `/workflows/${id}`);
  await expect(page.getByRole('heading', { level: 1, name })).toBeVisible();
  await page.getByRole('button', { name: 'List', exact: true }).click();
  const panel = page.getByRole('complementary', { name: 'Inspector' });
  await page.getByRole('button', { name: 'Edit hold' }).click();
  await panel.getByLabel('Id', { exact: true }).fill('reserve');
  await panel.getByLabel('Id', { exact: true }).press('Enter');
  await expect(page.getByRole('button', { name: 'Edit reserve' })).toBeVisible();
  const read = async () => (await api.call<{ ir: Record<string, Json> }>('GET', `/workflows/${id}`, undefined, 200)).body.ir;
  await expect(page.getByTestId('save-state')).toContainText('Saved · revision');
  const renamed = await read();
  const before = readActivity(renamed, 'reserve');
  expect(before).toEqual({ activity: 'order.preview', next: 'calculate' });
  const bound = replaceActivity(renamed, 'reserve', before.activity, 'order.reserve');
  const bypass = reconnectStep(bound, 'reserve', before.next, 'done');
  await panel.getByRole('textbox', { name: 'Activity', exact: true }).fill('order.reserve');
  const next = panel.getByRole('combobox', { name: 'Next', exact: true });
  await next.selectOption('done');
  await expect.poll(async () => (await read())['nodes']).toEqual(bypass['nodes']);
  await next.selectOption('calculate');
  const restored = reconnectStep(bypass, 'reserve', 'done', 'calculate');
  await expect.poll(async () => (await read())['nodes']).toEqual(restored['nodes']);
  const publish = async (number: number) => {
    await expect(page.getByTestId('save-state')).toContainText('Saved · revision');
    await expect(page.getByTestId('validation-summary')).toContainText('0 problems');
    const publishButton = page.getByRole('button', { name: 'Publish…' });
    await expect(publishButton).toBeEnabled();
    await publishButton.click();
    await page.getByRole('dialog', { name: 'Publish workflow' }).getByRole('button', { name: 'Publish', exact: true }).click();
    await expect(page.getByText(`Published version ${number}.`).first()).toBeVisible();
  };
  await publish(1);
  const first = await read();
  expect(first['nodes']).toMatchObject([{ cases: [{ target: 'reserve' }] }, { id: 'reserve' }, { artifactDigest: original }, { id: 'done' }]);
  const seen = new Map<string, string>();
  const crossSdk = process.env['SAGAT_STUDIO_CROSS_SDK'] === '1';
  let uncertain: string | undefined;
  let calls = 0;
  const worker = () => startWorker('order-pin-worker', {
    'order.reserve': (_input, ctx) => {
      calls++;
      seen.set(ctx.idempotencyKey, ctx.runId);
      if (ctx.runId === uncertain) throw ActivityFailure.outcomeUnknown('Reservation reply lost');
      return { n: 21 };
    },
  });
  const initial = await worker();
  await initial.stop();
  const input = { accepted: true, n: 21 };
  const a = await api.start(id, input);
  await expect.poll(async () => (await api.graph(a)).nodes.find(n => n.id === 'reserve')?.status).toBe('READY');

  await page.getByRole('button', { name: 'Edit calculate' }).click();
  await panel.getByLabel('Script', { exact: true }).selectOption({ label: 'triple-it (typescript)' });
  await panel.getByLabel('Built version').selectOption({ label: 'v1 · typescript' });
  await expect(panel.getByLabel('Artifact', { exact: true })).toHaveValue(replacement);
  await publish(2);
  const second = await read();
  expect(second['nodes']).toEqual(repinScript(first, 'calculate', original, replacement)['nodes']);
  type Version = { versionNumber: number; versionId: string };
  const versions = (await api.call<{ items: Version[] }>('GET', `/workflows/${id}/versions`, undefined, 200)).body.items;
  expect(versions.map(v => v.versionNumber).sort((a, b) => a - b)).toEqual([1, 2]);
  const b = crossSdk
    ? await startWithPython(id, versions.find(v => v.versionNumber === 2)!.versionId, input)
    : await api.start(id, input);
  expect(b).not.toBe(a);
  if (crossSdk) uncertain = b;
  const restarted = await worker();
  try {
    const ns = process.env['STUDIO_NAMESPACE_ID'];
    expect(ns).toBeTruthy();
    if (crossSdk) {
      expect(await api.until(b, 'MANUAL_REVIEW')).toBe('MANUAL_REVIEW');
      expect((await api.graph(b)).nodes.find(node => node.id === 'reserve')).toMatchObject({
        status: 'WAITING', failureCode: 'OUTCOME_UNKNOWN', attempt: 1,
      });
      expect([...seen.values()]).toContain(b);
      expect(await pythonOrder(['resolve', b], 'operator')).toEqual({ denied: 403 });
      expect((await api.journal(b)).filter(event => event.eventType === 'step.resolved')).toHaveLength(0);
      expect(await pythonOrder(['resolve', b], 'admin')).toEqual({ accepted: true, replay: true });
      expect((await api.journal(b)).filter(event => event.eventType === 'step.resolved')).toHaveLength(1);
      const query = new URLSearchParams({ action: 'saga.step_resolved', resourceType: 'run', resourceId: b + '/reserve' });
      const audit = await api.call<{ items: { actor: string }[] }>('GET', '/audit?' + query, undefined, 200);
      expect(audit.body.items).toMatchObject([{ actor: 'alice' }]);
    }
    for (const [run, number, digest] of [[a, 1, original], [b, 2, replacement]] as const) {
      await expect.poll(async () => (await api.run(run)).status, { timeout: 20_000 }).toBe('SUCCEEDED');
      const completed = await api.call<{ versionId: string }>('GET', `/runs/${run}`, undefined, 200);
      expect(completed.body.versionId).toBe(versions.find(v => v.versionNumber === number)!.versionId);
      if (crossSdk) {
        expect(await pythonOrder(['inspect', run], 'operator')).toEqual({
          status: 'SUCCEEDED', version: completed.body.versionId, leases: 1, decisions: number - 1,
        });
      }
      type Summary = { runId: string; artifactDigest: string; status: string; node: string };
      const executions = await api.call<{ items: Summary[] }>('GET', `/namespaces/${ns}/script-executions?digest=${encodeURIComponent(digest)}`, undefined, 200);
      expect(executions.body.items.filter(item => item.runId === run)).toMatchObject([
        { artifactDigest: digest, status: 'SUCCEEDED', node: 'calculate' },
      ]);
    }
    expect(seen.size).toBe(2);
    expect(calls).toBe(2);
  } finally {
    await restarted.stop();
  }
}

async function startWithPython(workflowId: string, versionId: string, input: Record<string, Json>): Promise<string> {
  const { run, replay, pin } = await pythonOrder(['start', workflowId, versionId, JSON.stringify(input)], 'operator') as { run: string; replay: string; pin: string };
  expect(replay).toBe(run);
  expect(pin).toBe(versionId);
  return run;
}

async function pythonOrder(args: string[], role: 'operator' | 'admin'): Promise<unknown> {
  const result = await promisify(execFile)('../../sdks/python/.venv/bin/python', ['support/order.py', ...args], {
    timeout: 30_000,
    env: {
      PATH: process.env['PATH'],
      PYTHONPATH: '../../sdks/python',
      STUDIO_ORIGIN: env.origin,
      STUDIO_NAMESPACE: env.namespace,
      STUDIO_ORDER_TOKEN: env.tokens[role],
    },
  });
  return JSON.parse(result.stdout) as unknown;
}
