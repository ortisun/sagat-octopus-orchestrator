import { isNodeId, isObject } from './ir';
import type { IrDocument } from './ir';

const keyOf = (body: string | undefined, node: string) => 'studio.script.v1/' + (body ?? '') + '/' + node;
const valid = (body: string | undefined, node: string) => (body === undefined || isNodeId(body)) && isNodeId(node);

export function originOf(doc: IrDocument, body: string | undefined, node: string) {
  if (!valid(body, node)) return undefined;
  const value = doc.metadata.labels?.[keyOf(body, node)];
  return typeof value === 'string' && /^[1-9]\d{0,14}\.[0-9a-f]{64}$/.test(value) ? value : undefined;
}

export function withOrigin(doc: IrDocument, body: string | undefined, node: string, value: string | undefined) {
  const current = doc.metadata.labels;
  if (!valid(body, node) || (current !== undefined && !isObject(current))) return doc;
  const key = keyOf(body, node);
  if (current?.[key] === value || (current?.[key] !== undefined && !originOf(doc, body, node))) return doc;
  const labels = { ...current };
  if (value === undefined) delete labels[key];
  else labels[key] = value;
  return { ...doc, metadata: { ...doc.metadata, labels } };
}

export function moveOrigin(doc: IrDocument, body: string | undefined, from: string, to: string) {
  const value = originOf(doc, body, from);
  return value ? withOrigin(withOrigin(doc, body, from, undefined), body, to, value) : doc;
}

/** The hint is only a lookup aid. Source access always requires an authorized request. */
export async function scriptOrigin(namespace: string, script: string, number: number, language: string, digest: string) {
  if (!globalThis.crypto?.subtle) return undefined;
  const data = new TextEncoder().encode(JSON.stringify([namespace, script, number, language, digest]));
  const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', data));
  return String(number) + '.' + Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
}
