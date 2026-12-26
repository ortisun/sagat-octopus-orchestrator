import { describe, expect, it } from 'vitest';
import { readCapabilities } from './capabilities';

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
