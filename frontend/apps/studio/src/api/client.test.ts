import { describe, expect, it, vi } from 'vitest';
import { ApiClient, path } from './client';
import { ApiError } from './errors';

type Seen = { url: string; init: RequestInit };

function client(respond: (seen: Seen) => Response | Promise<Response>, over: Partial<ConstructorParameters<typeof ApiClient>[0]> = {}) {
  const seen: Seen[] = [];
  const unauthenticated = vi.fn();
  const api = new ApiClient({
    baseUrl: '/v1',
    token: () => 'tok-123',
    namespace: () => 'payments',
    onUnauthenticated: unauthenticated,
    newKey: () => 'key-fixed-0001',
    fetch: ((url: string, init: RequestInit) => {
      const entry = { url, init };
      seen.push(entry);
      return Promise.resolve(respond(entry));
    }) as typeof fetch,
    ...over,
  });
  return { api, seen, unauthenticated };
}

const json = (body: unknown, status = 200, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json', ...headers } });

describe('ApiClient', () => {
  it('a_path_segment_of_dot_or_dot_dot_is_refused', () => {
    for (const id of ['.', '..']) expect(() => path`/runs/${id}/events`).toThrow();
    expect(path`/runs/${'job.1'}`).toBe('/runs/job.1');
  });

  it('refuses an unsafe numeric draft before it can be edited and autosaved with rounded values', async () => {
    const { api } = client(() => new Response('{"ir":{"nodes":[{"parameters":[{"literal":{"type":"json","value":{"id":9007199254740993}}}]}]}}', { headers: { 'content-type': 'application/json' } }));
    await expect(api.get('/workflows/id', { safeNumbers: true })).rejects.toMatchObject({ code: 'VALIDATION_FAILED' });
  });

  it('sends the token and the namespace to the page origin, and nothing that would carry state', async () => {
    const { api, seen } = client(() => json({ ok: true }));
    await expect(api.get('/workflows', { query: { limit: 25, cursor: undefined } })).resolves.toEqual({ ok: true });
    const { url, init } = seen[0]!;
    expect(url).toBe('/v1/workflows?limit=25');
    const headers = init.headers as Record<string, string>;
    expect(headers['Authorization']).toBe('Bearer tok-123');
    expect(headers['X-Octopus-Namespace']).toBe('payments');
    expect(headers['Idempotency-Key']).toBeUndefined();
    expect(init).toMatchObject({ method: 'GET', credentials: 'omit', redirect: 'error', cache: 'no-store', referrerPolicy: 'no-referrer' });
  });

  it('sends no Authorization header before sign-in', async () => {
    const { api, seen } = client(() => json({}), { token: () => undefined, namespace: () => undefined });
    await api.get('/health');
    const headers = seen[0]!.init.headers as Record<string, string>;
    expect(headers['Authorization']).toBeUndefined();
    expect(headers['X-Octopus-Namespace']).toBeUndefined();
  });

  it('gives every change an idempotency key, and a retry of the same intent can keep its own', async () => {
    const { api, seen } = client(() => json({ id: 1 }, 201));
    await api.post('/workflows', { body: { name: 'a' } });
    await api.put('/workflows/1', { body: { draftRevision: 1, ir: {} }, key: 'my-key-00001' });
    await api.delete('/x');
    const keys = seen.map((s) => (s.init.headers as Record<string, string>)['Idempotency-Key']);
    expect(keys).toEqual(['key-fixed-0001', 'my-key-00001', 'key-fixed-0001']);
    expect(seen[0]!.init.body).toBe('{"name":"a"}');
    expect((seen[0]!.init.headers as Record<string, string>)['Content-Type']).toBe('application/json');
  });

  it('refuses anything that is not a path of the page origin, so the token cannot be sent elsewhere', async () => {
    const { api, seen } = client(() => json({}));
    for (const bad of ['https://evil.example/x', '//evil.example/x', 'workflows', '/a/../b', '/a\\b']) {
      await expect(api.get(bad)).rejects.toThrow(/absolute paths/);
    }
    expect(seen).toHaveLength(0);
  });

  it('encodes what comes from the URL so it cannot change the path', () => {
    expect(path`/workflows/${'a/b?c#d'}/versions/${3}`).toBe('/workflows/a%2Fb%3Fc%23d/versions/3');
  });

  it('turns the envelope into an ApiError, and ends the session on a 401', async () => {
    const { api, unauthenticated } = client(() => json({ code: 'UNAUTHENTICATED', message: 'expired', retryable: false, traceId: 'b'.repeat(32) }, 401));
    const error = await api.get('/auth/context').catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).code).toBe('UNAUTHENTICATED');
    expect((error as ApiError).traceId).toBe('b'.repeat(32));
    expect(unauthenticated).toHaveBeenCalledOnce();
  });

  it('keeps the revision conflict and the throttle apart from other failures', async () => {
    const conflict = client(() => json({ code: 'CONFLICT', message: 'stale', retryable: false, traceId: 'c'.repeat(32), details: { current: 4 } }, 409));
    const e1 = (await conflict.api.put('/workflows/1', { body: {} }).catch((e: unknown) => e)) as ApiError;
    expect([e1.code, e1.status, e1.details]).toEqual(['CONFLICT', 409, { current: 4 }]);
    const limited = client(() => json({ code: 'RATE_LIMITED', message: 'slow down' }, 429, { 'retry-after': '3' }));
    const e2 = (await limited.api.get('/x').catch((e: unknown) => e)) as ApiError;
    expect([e2.code, e2.retryable, e2.retryAfterMs]).toEqual(['RATE_LIMITED', true, 3000]);
  });

  it('tells the caller the status of a success, and only of a success', async () => {
    const seen: number[] = [];
    const ok = client(() => json({ runId: 'r' }, 200));
    await ok.api.post('/runs', { body: {}, onStatus: (status) => seen.push(status) });
    const accepted = client(() => json({ runId: 'r' }, 202));
    await accepted.api.post('/runs', { body: {}, onStatus: (status) => seen.push(status) });
    const refused = client(() => json({ code: 'CONFLICT', message: 'held', retryable: false }, 409));
    await expect(refused.api.post('/runs', { body: {}, onStatus: (status) => seen.push(status) })).rejects.toMatchObject({ status: 409 });
    expect(seen).toEqual([200, 202]);
  });

  it('does not call a 200 with a page in it a success', async () => {
    const { api } = client(() => new Response('<html>login</html>', { status: 200, headers: { 'content-type': 'text/html' } }));
    await expect(api.get('/x')).rejects.toMatchObject({ code: 'INTERNAL' });
  });

  it('reports a network failure as a transport error, and a timeout too', async () => {
    const down = client(() => {
      throw new TypeError('Failed to fetch');
    });
    await expect(down.api.get('/x')).rejects.toMatchObject({ code: 'TRANSPORT', retryable: true });

    const slow = new ApiClient({
      baseUrl: '/v1',
      token: () => undefined,
      namespace: () => undefined,
      onUnauthenticated: () => {},
      timeoutMs: 20,
      fetch: ((_url: string, init: RequestInit) =>
        new Promise((_resolve, reject) => {
          init.signal?.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')));
        })) as typeof fetch,
    });
    await expect(slow.get('/x')).rejects.toMatchObject({ code: 'TRANSPORT' });
  });

  it('lets the caller cancel without calling it a failure of the platform', async () => {
    const controller = new AbortController();
    const api = new ApiClient({
      baseUrl: '/v1',
      token: () => undefined,
      namespace: () => undefined,
      onUnauthenticated: () => {},
      fetch: ((_url: string, init: RequestInit) =>
        new Promise((_resolve, reject) => {
          init.signal?.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')));
        })) as typeof fetch,
    });
    const pending = api.get('/x', { signal: controller.signal });
    controller.abort();
    await expect(pending).rejects.toMatchObject({ name: 'AbortError' });
  });

  it('understands an empty answer', async () => {
    const { api } = client(() => new Response(null, { status: 204 }));
    await expect(api.delete('/x')).resolves.toBeUndefined();
  });
});
