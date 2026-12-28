export const LABELLED_GRAPH_LIMIT = 1_000;

interface PositionedCard {
  position: { y: number };
  height?: number | undefined;
  measured?: { height?: number | undefined } | undefined;
}

/** Count vertically separate cards. A parent between two branches can share either row. */
export function visualRowCount(nodes: readonly PositionedCard[]): number {
  const intervals = nodes
    .map(node => ({ top: node.position.y, bottom: node.position.y + (node.measured?.height ?? node.height ?? 0) }))
    .filter(row => Number.isFinite(row.bottom))
    .sort((a, b) => a.bottom - b.bottom);
  let rows = 0;
  let bottom = -Infinity;
  for (const row of intervals) {
    if (row.top < bottom) continue;
    bottom = row.bottom;
    rows++;
  }
  return rows;
}
