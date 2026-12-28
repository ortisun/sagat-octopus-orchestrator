import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { AUTH_CONTEXT, TOKEN, fakePlatform } from '../../../test/render';
import { createApp } from '../../app/context';
import { Root } from '../../app/Root';

const id = '019b5d6e-0000-7000-8000-000000000001';
const record = { id, action: 'run.rerun', resourceType: 'run', resourceId: id, actor: 'reviewer', reason: 'Order delayed', traceId: '1'.repeat(32), createdAt: '2026-10-20T01:00:00Z' };

async function mount(allowed = true, page: (url: URL) => unknown = () => ({ items: [record] })) {
  history.replaceState(null, '', '/studio/audit');
  const platform = fakePlatform({
    'GET /namespaces': () => ({ items: [{ id, slug: 'orders' }] }),
    'GET /audit': (_, url) => page(new URL(url, location.origin)),
  });
  const app = createApp({ fetch: platform.fetcher, settings: { oidc: null, traceUrl: 'https://trace.example.org/{traceId}' } });
  app.namespace.set(undefined);
  await app.session.signIn(TOKEN, () => Promise.resolve({ ...AUTH_CONTEXT, permissions: allowed ? ['audit:read', 'run:read'] : [] } as never));
  render(<Root app={app} />);
  await screen.findByRole('heading', { name: allowed ? 'Audit log' : 'Page not found' });
  return { user: userEvent.setup(), calls: () => platform.calls.filter(c => c.url.startsWith('/v1/audit')) };
}

afterEach(() => {
  history.replaceState(null, '', '/');
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('the_page_is_absent_without_audit_read', async () => {
  const { calls } = await mount(false);
  expect(screen.queryByRole('link', { name: 'Audit log' })).toBeNull();
  expect(calls()).toHaveLength(0);
});

it('the_filters_never_reach_the_address', async () => {
  const { user, calls } = await mount(true, url => url.searchParams.has('cursor')
    ? { items: [] } : { items: [record], nextCursor: 'more' });
  expect(await screen.findByRole('link', { name: 'Audit log' })).toBeVisible();
  await user.type(screen.getByLabelText('Actor'), 'person+id');
  await user.type(screen.getByLabelText('Resource type'), 'run');
  await user.type(screen.getByLabelText('Resource ID'), 'a&b');
  fireEvent.change(screen.getByLabelText('From (inclusive)'), { target: { value: '2026-10-19T17:00' } });
  fireEvent.change(screen.getByLabelText('Until (exclusive)'), { target: { value: '2026-10-22T17:00' } });
  await user.click(screen.getByRole('button', { name: 'Apply filters' }));
  await user.click(await screen.findByRole('button', { name: 'Next page' }));
  await screen.findByText(/No matching records/);
  expect(Object.fromEntries(new URL(calls().at(-1)!.url, location.origin).searchParams)).toMatchObject({
    actor: 'person+id', resourceType: 'run', resourceId: 'a&b', cursor: 'more',
    from: new Date('2026-10-19T17:00').toISOString(), to: new Date('2026-10-22T17:00').toISOString(),
  });
  expect(location.pathname + location.search + location.hash).toBe('/studio/audit');
  await user.click(screen.getByRole('button', { name: 'Previous page' }));
  expect(await screen.findByText('Order delayed')).toBeVisible();
});

it('the_picker_suggests_the_known_actions_and_accepts_any_text', async () => {
  const { user, calls } = await mount();
  const field = screen.getByLabelText<HTMLInputElement>('Action');
  const choices = Array.from(field.list!.options, o => o.value);
  expect(choices).toContain('publication.policy_changed');
  expect(choices).not.toContain('access.denied.cross_tenant');
  await user.type(field, 'future.action');
  await user.click(screen.getByRole('button', { name: 'Apply filters' }));
  await waitFor(() => expect(calls().at(-1)!.url).toContain('action=future.action'));
});

it('requires an explicit namespace choice to follow a tenant-wide record', async () => {
  const { user } = await mount();
  await user.click(await screen.findByRole('button', { name: 'run.rerun' }));
  expect(screen.queryByRole('link', { name: /Open run/ })).toBeNull();
  await user.selectOptions(await screen.findByLabelText('Resource namespace'), 'orders');
  expect(screen.getByRole('link', { name: 'Open run in orders' })).toHaveAttribute('href', '/studio/runs/' + id);
});

it('opens the record and trace, leaving an unsafe resource as text', async () => {
  const { user } = await mount(true, () => ({ items: [{ ...record, resourceId: '..' }] }));
  await user.click(await screen.findByRole('button', { name: 'run.rerun' }));
  expect(screen.getByRole('link', { name: 'Open trace' })).toHaveAttribute('href', 'https://trace.example.org/' + record.traceId);
  expect(screen.queryByRole('link', { name: 'Open run' })).toBeNull();
});

it('the_download_stops_at_ten_thousand_and_says_so', async () => {
  let requests = 0;
  const { user, calls } = await mount(true, url => {
    if (url.searchParams.get('limit') !== '200') return { items: [record] };
    requests += 1;
    return { items: Array.from({ length: 200 }, (_, i) => ({ ...record, id: String(requests * 200 + i) })), nextCursor: String(requests) };
  });
  const create = vi.fn(() => 'blob:download');
  vi.stubGlobal('URL', class extends URL { static override createObjectURL = create; static override revokeObjectURL = vi.fn(); });
  const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
  await user.type(screen.getByLabelText('Actor'), 'reviewer');
  await user.click(screen.getByRole('button', { name: 'Apply filters' }));
  await user.click(await screen.findByRole('button', { name: /Download JSON/ }));
  await screen.findByText(/stopped at 10,000/i);
  expect(requests).toBe(50);
  expect(calls().slice(-50).every(call => call.url.includes('actor=reviewer'))).toBe(true);
  expect(click).toHaveBeenCalledTimes(1);
  expect(create).toHaveBeenCalledOnce();
});

it('hides old results when the server revokes access', async () => {
  const { user } = await mount(true, url => url.searchParams.has('actor')
    ? new Response(JSON.stringify({ code: 'FORBIDDEN', message: 'Access denied' }), { status: 403, headers: { 'content-type': 'application/json' } })
    : { items: [record] });
  await screen.findByText('Order delayed');
  await user.type(screen.getByLabelText('Actor'), 'revoked');
  await user.click(screen.getByRole('button', { name: 'Apply filters' }));
  await screen.findByText('FORBIDDEN');
  expect(screen.queryByText('Order delayed')).toBeNull();
  expect(screen.queryByRole('button', { name: /Download JSON/ })).toBeNull();
});
