import { expect, it, vi } from 'vitest';
import { collectPagesBounded } from './collectPagesBounded';
import { ApiError } from './errors';

const limits = { bytes: 100, items: 10, pages: 5 };
const refused = new ApiError({ status: 429, code: 'RATE_LIMITED', message: 'Slow down', retryAfterMs: 3000 });

it('counts UTF-8 bytes and never writes half a JSON line', async () => {
  const rows = ['é', '😀'];
  const data = await collectPagesBounded(() => Promise.resolve({ items: rows }), { ...limits, bytes: 10 }, new AbortController().signal);
  expect(data).toEqual({ lines: ['"é"\n'], stopped: 'bytes' });
});

it('stops at the page bound and preserves order', async () => {
  const data = await collectPagesBounded(cursor => Promise.resolve({ items: [cursor ?? 'first'], nextCursor: cursor ? 'third' : 'second' }), { ...limits, pages: 2 }, new AbortController().signal);
  expect(data).toEqual({ lines: ['"first"\n', '"second"\n'], stopped: 'pages' });
});

it('honours Retry-After and refuses a third throttled response', async () => {
  vi.useFakeTimers();
  try {
    const load = vi.fn(() => Promise.reject(refused));
    const result = expect(collectPagesBounded(load, limits, new AbortController().signal)).rejects.toBe(refused);
    await vi.advanceTimersByTimeAsync(2999);
    expect(load).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(3001);
    await result;
    expect(load).toHaveBeenCalledTimes(3);
  } finally { vi.useRealTimers(); }
});

it('aborts a throttled request without fetching another page', async () => {
  const controller = new AbortController();
  const load = vi.fn(() => Promise.reject(refused));
  const result = collectPagesBounded(load, limits, controller.signal);
  await Promise.resolve();
  controller.abort();
  await expect(result).rejects.toMatchObject({ name: 'AbortError' });
  expect(load).toHaveBeenCalledOnce();
});

it('rejects a repeated cursor instead of saving duplicates', async () => {
  await expect(collectPagesBounded(() => Promise.resolve({ items: [1], nextCursor: 'same' }), limits, new AbortController().signal)).rejects.toThrow(/progress/);
});
