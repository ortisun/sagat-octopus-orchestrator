import { CircleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

export function ValidationMessage({ children, id }: { children: ReactNode; id?: string }) {
  return (
    <span className="validation-message error" id={id} role="alert">
      <CircleAlert size={16} aria-hidden="true" />
      <span>{children}</span>
    </span>
  );
}
