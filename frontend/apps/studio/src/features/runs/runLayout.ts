import type { RuntimeEdge } from '../../api/types';
import { LABELLED_GRAPH_LIMIT } from '../../model/graphFraming';
import { layoutGraph, type LayoutNode, type Point } from '../../model/layout';

const GAP = 56;

/** Match the editor's order even when the runtime lists the continuation before the body. */
function priority(kind: RuntimeEdge['kind']) {
  switch (kind) {
    case 'begin': case 'approve': case 'true': case 'case': case 'branch': return 0;
    case 'reconcile': case 'expire': case 'error': case 'timeout': return 2;
    default: return 1;
  }
}

/** The derived steps use their owner's column. Only real execution links are drawn. */
export function layoutRun(nodes: LayoutNode[], edges: readonly RuntimeEdge[]): Map<string, Point> {
  if (nodes.length > LABELLED_GRAPH_LIMIT) return layoutGraph(nodes, edges, 'LR');
  const byId = new Map(nodes.map(node => [node.id, node]));
  const derived = nodes.filter(node => /~[cr]$/.test(node.id) && byId.has(node.id.slice(0, -2)));
  const extra = new Set(derived.map(node => node.id));
  const main = nodes.filter(node => !extra.has(node.id));
  const links = edges.filter(edge => !extra.has(edge.from) && !extra.has(edge.to));
  const byPort = (a: RuntimeEdge, b: RuntimeEdge) => priority(a.kind) - priority(b.kind);
  let at = layoutGraph(main, links.sort(byPort), 'LR');
  if (!derived.length) return at;
  const ownerOf = (node: LayoutNode) => byId.get(node.id.slice(0, -2))!;
  const centredX = (node: LayoutNode) => {
    const owner = ownerOf(node);
    return at.get(owner.id)!.x + (owner.width - node.width) / 2;
  };
  const overlapsColumn = (x: number, width: number, other: LayoutNode) => {
    const left = at.get(other.id)!.x;
    return left + other.width + 20 > x && left < x + width + 20;
  };
  const lookups = derived.filter(node => node.id.endsWith('~r'));
  const blocked = lookups.some(node => {
    const x = centredX(node);
    const top = at.get(ownerOf(node).id)!.y;
    return main.some(other => at.get(other.id)!.y > top && overlapsColumn(x, node.width, other));
  });
  // Keep lookups in the forward layout if a vertical connection would cut through a sibling.
  if (blocked) {
    const forward = main.concat(lookups);
    const included = new Set(forward.map(node => node.id));
    at = layoutGraph(forward, edges.filter(edge => included.has(edge.from) && included.has(edge.to)).sort(byPort), 'LR');
  } else {
    for (const node of lookups) {
      const owner = ownerOf(node);
      at.set(node.id, { x: centredX(node), y: at.get(owner.id)!.y + owner.height + GAP });
    }
  }
  const floor = Math.max(...main.concat(lookups).map(node => at.get(node.id)!.y + node.height)) + GAP;
  const placed: LayoutNode[] = [];
  for (const node of derived) {
    if (!node.id.endsWith('~c')) continue;
    const x = centredX(node);
    let y = floor;
    for (const other of placed) {
      if (overlapsColumn(x, node.width, other)) y = Math.max(y, at.get(other.id)!.y + other.height + GAP);
    }
    at.set(node.id, { x, y });
    placed.push(node);
  }
  return at;
}
