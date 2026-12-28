import { describe, expect, it } from 'vitest';
import { visualRowCount } from './graphFraming';

describe('visualRowCount', () => {
  it('does not count the centred parent of a fork as another row', () => {
    expect(visualRowCount([0, 80, 160, 320].map(y => ({ position: { y }, height: 104 })))).toBe(3);
  });

  it('groups cards with different heights when their visual centres share a row', () => {
    expect(visualRowCount([
      { position: { y: 0 }, height: 88 },
      { position: { y: -12 }, height: 112 },
      { position: { y: 136 }, height: 112 },
    ])).toBe(2);
  });

  it('keeps a fan-out with six visibly separated branches as six rows', () => {
    expect(visualRowCount(Array.from({ length: 6 }, (_, index) => ({ position: { y: index * 136 }, height: 112 })))).toBe(6);
  });
});
