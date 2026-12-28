import { CircleAlert, CircleCheck, Info, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

type Tone = 'error' | 'warn' | 'info' | 'ok';

/** A message in the page. Errors and warnings are announced; information is not. */
export function Banner({ tone, children, title }: { tone: Tone; children: ReactNode; title?: string }) {
  const Icon = { error: CircleAlert, warn: TriangleAlert, info: Info, ok: CircleCheck }[tone];
  return (
    <div className={`banner studio-banner ${tone}`} role={tone === 'error' || tone === 'warn' ? 'alert' : 'status'}>
      <Icon aria-hidden="true" size={18} />
      {title ? <strong>{title} </strong> : null}
      {children}
    </div>
  );
}
