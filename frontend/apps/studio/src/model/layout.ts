import { LABELLED_GRAPH_LIMIT } from './graphFraming';
import { graphlib, layout } from '@dagrejs/dagre';

export interface Point {
  x: number;
  y: number;
}

export interface LayoutNode {
  id: string;
  width: number;
  height: number;
}

export interface LayoutEdge {
  from: string;
  to: string;
}

export type Direction = 'LR' | 'TB';

/** Above this many nodes the careful layout is too slow to be interactive (D147). */
export const LAYERED_ABOVE = 1500;

const GAP_X = 44;
const LABELLED_RANK_GAP = 100;
const GAP_Y = 24;
const BRANCH_GAP = 56;

/**
 * Preserve the order of the ports, which a crossing minimiser cannot infer from a node.
 * A branch owns enough space for all its leaves. A join spanning a whole rank starts
 * a fresh tree. Leave uneven joins, cycles and separate components to Dagre.
 */
function orderedLayout(nodes: readonly LayoutNode[], edges: readonly LayoutEdge[], direction: Direction) {
  const byId = new Map(nodes.map(node => [node.id, node]));
  const children = new Map(nodes.map(node => [node.id, new Set<LayoutNode>()]));
  const targets = new Set<string>();
  for (const edge of edges) {
    const child = byId.get(edge.to);
    const links = children.get(edge.from);
    if (!child || !links) continue;
    links.add(child);
    targets.add(child.id);
  }
  const roots = nodes.filter(node => !targets.has(node.id));
  if (roots.length !== 1) return;
  const ranks = [roots];
  const seen = new Set(roots);
  const joins = new Set<LayoutNode>();
  for (const rank of ranks) {
    const next = new Set<LayoutNode>();
    for (const node of rank) {
      for (const child of children.get(node.id)!) {
        if (seen.has(child)) return;
        if (next.has(child)) joins.add(child);
        next.add(child);
      }
    }
    if (!next.size) break;
    if (joins.size && [...next].some(node => joins.has(node)) &&
        (next.size !== 1 || rank.some(node => !children.get(node.id)!.size))) return;
    for (const node of next) seen.add(node);
    ranks.push([...next]);
  }
  if (seen.size !== nodes.length) return;

  const horizontal = direction === 'LR';
  const depth = (node: LayoutNode) => horizontal ? node.width : node.height;
  const breadth = (node: LayoutNode) => horizontal ? node.height : node.width;
  const spans = new Map<LayoutNode, number>();
  for (const rank of ranks.slice().reverse()) {
    for (const node of rank) {
      let space = 0;
      for (const child of children.get(node.id)!) {
        if (!joins.has(child)) space += (space ? BRANCH_GAP : 0) + spans.get(child)!;
      }
      spans.set(node, Math.max(breadth(node), space));
    }
  }
  const centre = 16 + Math.max(...spans.values()) / 2;
  const centres = new Map<LayoutNode, number>();
  const positions = new Map<string, Point>();
  let offset = 16;
  for (const rank of ranks) {
    const size = Math.max(...rank.map(depth));
    for (const node of rank) {
      const middle = centres.get(node) ?? centre;
      const along = Math.round(offset + (size - depth(node)) / 2);
      const across = Math.round(middle - breadth(node) / 2);
      positions.set(node.id, horizontal ? { x: along, y: across } : { x: across, y: along });
      const links = children.get(node.id)!;
      let cursor = middle - spans.get(node)! / 2;
      for (const child of links) {
        if (joins.has(child)) continue;
        const span = spans.get(child)!;
        centres.set(child, links.size === 1 ? middle : cursor + span / 2);
        cursor += span + BRANCH_GAP;
      }
    }
    offset += size + (horizontal ? LABELLED_RANK_GAP : BRANCH_GAP);
  }
  return positions;
}

/**
 * Where to draw each node (top-left corner). Positions are computed, not stored: the document
 * stays what the platform stores, a refresh does not move anything, and two people see the same
 * picture (D147, G148).
 */
export function layoutGraph(nodes: readonly LayoutNode[], edges: readonly LayoutEdge[], direction: Direction): Map<string, Point> {
  if (nodes.length > LAYERED_ABOVE) return layeredLayout(nodes, edges, direction);
  if (nodes.length <= LABELLED_GRAPH_LIMIT) {
    const ordered = orderedLayout(nodes, edges, direction);
    if (ordered) return ordered;
  }
  const graph = new graphlib.Graph({ multigraph: false, compound: false });
  graph.setGraph({ rankdir: direction, nodesep: GAP_Y, ranksep: direction === 'LR' && nodes.length <= LABELLED_GRAPH_LIMIT ? LABELLED_RANK_GAP : GAP_X, marginx: 16, marginy: 16 });
  graph.setDefaultEdgeLabel(() => ({}));
  const known = new Set<string>();
  for (const node of nodes) {
    graph.setNode(node.id, { width: node.width, height: node.height });
    known.add(node.id);
  }
  for (const edge of edges) {
    if (known.has(edge.from) && known.has(edge.to) && edge.from !== edge.to) graph.setEdge(edge.from, edge.to);
  }
  layout(graph);
  const out = new Map<string, Point>();
  for (const node of nodes) {
    const placed = graph.node(node.id) as Point;
    out.set(node.id, { x: Math.round(placed.x - node.width / 2), y: Math.round(placed.y - node.height / 2) });
  }
  return out;
}

/**
 * A cheap layered layout: a node goes in the column of the longest path that reaches it, and in
 * the order it came in within it. Linear in the size of the graph, and it tolerates a cycle (the
 * nodes of one are placed after whatever reached them first).
 */
export function layeredLayout(nodes: readonly LayoutNode[], edges: readonly LayoutEdge[], direction: Direction): Map<string, Point> {
  const index = new Map(nodes.map((n, i) => [n.id, i]));
  const out: number[][] = nodes.map(() => []);
  const indegree = nodes.map(() => 0);
  for (const edge of edges) {
    const from = index.get(edge.from);
    const to = index.get(edge.to);
    if (from === undefined || to === undefined || from === to) continue;
    (out[from] as number[]).push(to);
    indegree[to] = (indegree[to] as number) + 1;
  }
  const rank = nodes.map(() => 0);
  const queue: number[] = [];
  nodes.forEach((_, i) => {
    if (indegree[i] === 0) queue.push(i);
  });
  const placed = new Set<number>();
  let head = 0;
  const drain = () => {
    while (head < queue.length) {
      const at = queue[head++] as number;
      placed.add(at);
      for (const to of out[at] as number[]) {
        // A link back to a node already placed closes a cycle: it must not push that node along.
        if (placed.has(to)) continue;
        rank[to] = Math.max(rank[to] as number, (rank[at] as number) + 1);
        indegree[to] = (indegree[to] as number) - 1;
        if (indegree[to] === 0) queue.push(to);
      }
    }
  };
  drain();
  // What is left sits on a cycle: start each from the first one not placed yet.
  for (let i = 0; i < nodes.length; i++) {
    if (placed.has(i)) continue;
    indegree[i] = 0;
    queue.push(i);
    drain();
  }
  const rows = new Map<number, number>();
  const result = new Map<string, Point>();
  const width = Math.max(...nodes.map((n) => n.width), 1);
  const height = Math.max(...nodes.map((n) => n.height), 1);
  nodes.forEach((node, i) => {
    const column = rank[i] as number;
    const row = rows.get(column) ?? 0;
    rows.set(column, row + 1);
    result.set(node.id, direction === 'LR' ? { x: column * (width + GAP_X), y: row * (height + GAP_Y) } : { x: row * (width + GAP_Y), y: column * (height + GAP_X) });
  });
  return result;
}
