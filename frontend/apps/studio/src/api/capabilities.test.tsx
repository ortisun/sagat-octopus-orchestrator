import { act, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { AUTH_CONTEXT, TOKEN, fakePlatform, renderApp } from '../../test/render';
import { createApp } from '../app/context';
import { readCapabilities, useCapabilities } from './capabilities';

describe('workflow capabilities', () => {
  it('ignores unknown names and handles older servers without activating new fields', () => {
    expect(readCapabilities({})).toEqual({ collectionOperators: false, resetReapply: false });
    expect(readCapabilities({ capabilities: ['other.feature', 'workflow.collection-operators-next'] }))
      .toEqual({ collectionOperators: false, resetReapply: false });
    expect(readCapabilities({ capabilities: ['future.capability', 'workflow.collection-operators'] }))
      .toEqual({ collectionOperators: true, resetReapply: false });
    expect(readCapabilities({ capabilities: ['workflow.reset-reapply'] }))
      .toEqual({ collectionOperators: false, resetReapply: true });
  });
});

function Switches() {
  const flags = useCapabilities();
  return <output>{flags.collectionOperators ? 'Operators on' : 'Operators off'}</output>;
}

it('withdraws a previously advertised capability on a failed refresh and recovers on the next read', async () => {
  let available = true;
  const platform = fakePlatform({
    'GET /version': () => available
      ? { capabilities: ['future.feature', 'workflow.collection-operators'] }
      : new Response(null, { status: 503 }),
  });
  const app = createApp({ fetch: platform.fetcher });
  await app.session.signIn(TOKEN, () => Promise.resolve({ ...AUTH_CONTEXT, role: 'admin' as const }));
  renderApp(<Switches />, { app });
  expect(await screen.findByText('Operators on')).toBeInTheDocument();
  available = false;
  await act(async () => app.queries.invalidateQueries());
  expect(await screen.findByText('Operators off')).toBeInTheDocument();
  available = true;
  await act(async () => app.queries.invalidateQueries());
  expect(await screen.findByText('Operators on')).toBeInTheDocument();
  expect(platform.calls.map((call) => call.url)).toEqual(['/v1/version', '/v1/version', '/v1/version']);
});
