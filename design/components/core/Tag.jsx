import React from 'react';

const CSS = `
.jrs-tag {
  display: inline-flex; align-items: center; gap: 6px;
  font-family: var(--font-sans); font-weight: var(--fw-medium); font-size: var(--fs-sm);
  color: var(--text-secondary); background: var(--surface-2);
  border: 1px solid var(--border-soft); border-radius: var(--r-pill);
  padding: 5px 12px; line-height: 1; white-space: nowrap;
  transition: background var(--dur-fast) var(--ease-out), color var(--dur-fast), border-color var(--dur-fast), transform var(--dur-fast) var(--ease-jelly);
}
.jrs-tag--clickable { cursor: pointer; }
.jrs-tag--clickable:hover { background: var(--surface-3); color: var(--text-strong); border-color: var(--border); transform: translateY(-1px); }
.jrs-tag--selected { background: var(--brand-soft); color: var(--violet-200); border-color: var(--violet-700); }
.jrs-tag__x { display: inline-flex; cursor: pointer; opacity: 0.7; margin-right: -3px; border: none; background: none; color: inherit; padding: 0; }
.jrs-tag__x:hover { opacity: 1; }
.jrs-tag__x svg { width: 13px; height: 13px; display: block; }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-tag-css')) {
  const s = document.createElement('style'); s.id = 'jrs-tag-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

const Close = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round">
    <path d="M5 5l14 14M19 5L5 19" />
  </svg>
);

export function Tag({ selected = false, onRemove, onClick, className = '', children, ...rest }) {
  const clickable = !!onClick;
  const cls = [
    'jrs-tag', clickable ? 'jrs-tag--clickable' : '', selected ? 'jrs-tag--selected' : '', className,
  ].filter(Boolean).join(' ');
  return (
    <span className={cls} onClick={onClick} {...rest}>
      {children}
      {onRemove && (
        <button className="jrs-tag__x" aria-label="Remove" onClick={(e) => { e.stopPropagation(); onRemove(e); }}>
          <Close />
        </button>
      )}
    </span>
  );
}
