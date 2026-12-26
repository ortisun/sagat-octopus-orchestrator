import { isNodeId, isObject } from './ir';
import type { IrDocument } from './ir';
import { openDraft, toWire } from './documentIO';

export function bodiesOf(doc: IrDocument): Record<string, unknown> {
  return isObject(doc['bodies']) ? doc['bodies'] : {};
}

export function bodyOf(doc: IrDocument, name: string) {
  const bodies = bodiesOf(doc);
  const value = Object.hasOwn(bodies, name) ? bodies[name] : undefined;
  return isObject(value) && Array.isArray(value['nodes']) ? value : undefined;
}

export function bodyOwners(doc: IrDocument, name: string): number {
  const graphs = [doc, ...Object.values(bodiesOf(doc))];
  let count = 0;
  for (const graph of graphs) {
    if (!isObject(graph) || !Array.isArray(graph['nodes'])) continue;
    for (const node of graph['nodes']) {
      if (isObject(node) && node['body'] === name && ['while', 'repeatUntil', 'forEach'].includes(String(node['type']))) count++;
    }
  }
  return count;
}

export function createBody(doc: IrDocument, name: string): IrDocument {
  const bodies = bodiesOf(doc);
  if (!isNodeId(name) || Object.hasOwn(bodies, name) || (doc['bodies'] !== undefined && !isObject(doc['bodies']))) return doc;
  return { ...doc, bodies: { ...bodies, [name]: { entrypoint: '', nodes: [] } } };
}

export function graphOf(root: IrDocument, name: string | undefined) {
  if (name === undefined) return root;
  const body = bodyOf(root, name);
  if (!body) return undefined;
  const { doc } = openDraft(body);
  return { ...doc, metadata: root.metadata, triggers: [] };
}

/** Never copy root metadata or the editor's graph defaults into a body. */
export function editGraph(root: IrDocument, name: string | undefined, edit: (doc: IrDocument) => IrDocument): IrDocument {
  if (name === undefined) return edit(root);
  const body = bodyOf(root, name);
  if (!body) return root;
  const { doc, extras } = openDraft(body);
  const graph = { ...doc, metadata: root.metadata, triggers: [] };
  const next = edit(graph);
  if (next === graph) return root;
  const updated = { ...body, entrypoint: next.entrypoint, nodes: toWire(next, extras)['nodes'] };
  return { ...root, metadata: next.metadata, bodies: { ...bodiesOf(root), [name]: updated } };
}
