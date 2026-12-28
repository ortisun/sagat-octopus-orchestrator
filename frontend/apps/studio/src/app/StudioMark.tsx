/** The two endpoints trace an S through the workflow. */
export function StudioMark() {
  return (
    <span className="shell-mark" aria-hidden="true">
      <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2">
        <path d="M16 5H9a3.5 3.5 0 0 0 0 7h6a3.5 3.5 0 0 1 0 7H8" />
        <circle cx="17.5" cy="5" r="2" />
        <circle cx="6.5" cy="19" r="2" />
      </svg>
    </span>
  );
}
