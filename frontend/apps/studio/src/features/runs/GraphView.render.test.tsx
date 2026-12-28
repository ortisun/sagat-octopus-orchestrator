import { render, screen } from '@testing-library/react';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { modelFromGraph } from '../../model/runGraph';
import { viewPolicy } from './canvas';
import { GraphView } from './GraphView';

beforeAll(() => {
  vi.stubGlobal('ResizeObserver', class {
    observe() { /* jsdom has no layout to report */ }
    unobserve() { /* jsdom has no layout to report */ }
    disconnect() { /* jsdom has no layout to report */ }
  });
});

describe('GraphView controls', () => {
  it('makes camera fitting and the graph key explicit without removing the table alternative', () => {
    const model = modelFromGraph({
      runId: '019b5d6e-0000-7000-8000-000000000001',
      projectionSeq: 2,
      nodes: [{ id: 'validate', type: 'activity', status: 'SUCCEEDED' }],
      edges: [],
    });

    render(
      <GraphView
        model={model}
        order={['validate']}
        flash={{ gen: 0, ids: new Set() }}
        policy={viewPolicy(1)}
        selectedId={undefined}
        onSelect={vi.fn()}
        onShowTable={vi.fn()}
      />,
    );

    expect(screen.getByRole('button', { name: 'Fit graph' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Open the table view' })).toBeInTheDocument();
    expect(screen.getByText('Graph key')).toBeInTheDocument();
  });
});
