import { collectPagesBounded } from '../../api/collectPagesBounded';
import type { ApiClient } from '../../api/client';
import type { components, operations } from '../../api/schema';

export type AuditRecord = components['schemas']['AuditRecord'];
export type Filters = Omit<NonNullable<operations['listAuditRecords']['parameters']['query']>, 'cursor' | 'limit'>;

export function readPage(api: ApiClient, filters: Filters, cursor: string | undefined, signal: AbortSignal, limit = 50) {
  return api.get<components['schemas']['AuditPage']>('/audit', { query: { ...filters, cursor, limit }, signal });
}

const maximum = 10_000;

/** Download only a complete result or an explicitly bounded prefix. Never save a failed request. */
export async function downloadAudit(api: ApiClient, filters: Filters, signal: AbortSignal) {
  const { lines, stopped } = await collectPagesBounded(
    (cursor, limit) => readPage(api, filters, cursor, signal, limit),
    { items: maximum, pages: 250, bytes: 32 * 1024 * 1024 },
    signal,
  );
  signal.throwIfAborted();
  if (!lines.length) return stopped ? 'No file saved. The first record exceeds 32 MiB.' : 'No records to download.';
  const url = URL.createObjectURL(new Blob(lines, { type: 'application/x-ndjson' }));
  try {
    const link = document.createElement('a');
    link.href = url;
    link.download = 'audit.jsonl';
    link.click();
  } finally {
    setTimeout(() => URL.revokeObjectURL(url), 0);
  }
  if (!stopped) return `Downloaded all ${lines.length} matching records.`;
  const limit = { items: '10,000 records', pages: '250 pages', bytes: '32 MiB' };
  return `Download stopped at ${limit[stopped]}. Narrow the filters for the rest.`;
}
