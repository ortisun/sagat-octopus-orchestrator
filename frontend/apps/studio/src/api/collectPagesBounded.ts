import { isApiError } from './errors';
import type { Page } from './types';

type Limits = { pages: number; items: number; bytes: number };

function wait(ms: number, signal: AbortSignal) {
  signal.throwIfAborted();
  return new Promise<void>((resolve, reject) => {
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', cancel);
      resolve();
    }, ms);
    function cancel() {
      clearTimeout(timer);
      reject(new DOMException('Download cancelled', 'AbortError'));
    }
    signal.addEventListener('abort', cancel, { once: true });
  });
}

/** Collect only whole JSON lines, preserving page order. A failed page invalidates the download. */
export async function collectPagesBounded<T>(
  load: (cursor: string | undefined, limit: number) => Promise<Page<T>>,
  limits: Limits,
  signal: AbortSignal,
): Promise<{ lines: string[]; stopped?: keyof Limits }> {
  const lines: string[] = [];
  const encoder = new TextEncoder();
  const seen = new Set<string>();
  let bytes = 0;
  let refusals = 0;
  let cursor: string | undefined;
  for (;;) {
    signal.throwIfAborted();
    let page: Page<T>;
    try {
      page = await load(cursor, Math.min(200, limits.items - lines.length));
    } catch (error) {
      if (!isApiError(error) || error.status !== 429 || ++refusals >= 3) throw error;
      await wait(error.retryAfterMs ?? 1000, signal);
      continue;
    }
    signal.throwIfAborted();
    for (const item of page.items) {
      if (lines.length >= limits.items) return { lines, stopped: 'items' };
      const line = JSON.stringify(item) + '\n';
      bytes += encoder.encode(line).length;
      if (bytes > limits.bytes) return { lines, stopped: 'bytes' };
      lines.push(line);
    }
    if (!page.nextCursor) return { lines };
    cursor = page.nextCursor;
    if (seen.has(cursor) || !page.items.length) throw new Error('Pagination made no progress');
    seen.add(cursor);
    if (lines.length >= limits.items) return { lines, stopped: 'items' };
    if (seen.size >= limits.pages) return { lines, stopped: 'pages' };
  }
}
