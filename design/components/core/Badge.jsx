import React from 'react';

const CSS = `
.jrs-badge {
  display: inline-flex; align-items: center; gap: 5px;
  font-family: var(--font-sans); font-weight: var(--fw-bold);
  font-size: var(--fs-micro); letter-spacing: var(--ls-wide); text-transform: uppercase;
  padding: 4px 9px; border-radius: var(--r-pill); line-height: 1; white-space: nowrap;
  border: 1px solid transparent;
}
.jrs-badge--lg { font-size: var(--fs-xs); padding: 6px 12px; }
.jrs-badge__dot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
.jrs-badge--live .jrs-badge__dot { animation: jrs-badge-pulse 1.4s var(--ease-in-out) infinite; }
@keyframes jrs-badge-pulse { 50% { opacity: 0.35; transform: scale(0.7); } }

.jrs-badge--neutral { background: var(--surface-3); color: var(--text-secondary); border-color: var(--border-soft); }
.jrs-badge--brand   { background: var(--brand-soft); color: var(--violet-300); }
.jrs-badge--solid   { background: var(--grad-brand); color: #fff; box-shadow: var(--inset-glass); }
.jrs-badge--success { background: rgba(46,212,127,0.16); color: var(--green-500); }
.jrs-badge--warning { background: rgba(255,176,32,0.16); color: var(--amber-500); }
.jrs-badge--danger  { background: rgba(255,90,95,0.16); color: var(--red-500); }
.jrs-badge--live    { background: rgba(255,77,131,0.18); color: var(--berry-400); }
.jrs-badge--rating  { background: rgba(245,197,24,0.16); color: var(--gold-500); }
.jrs-badge--hdr     { background: linear-gradient(135deg,#ffd95e,#f5c518); color: #1a1d2a; }
.jrs-badge--quality { background: var(--ink-1000); color: var(--text-default); border-color: var(--border); font-family: var(--font-mono); letter-spacing: 0; }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-badge-css')) {
  const s = document.createElement('style'); s.id = 'jrs-badge-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function Badge({ tone = 'neutral', size = 'md', dot = false, className = '', children, ...rest }) {
  const cls = [
    'jrs-badge', `jrs-badge--${tone}`, size === 'lg' ? 'jrs-badge--lg' : '', className,
  ].filter(Boolean).join(' ');
  return (
    <span className={cls} {...rest}>
      {(dot || tone === 'live') && <span className="jrs-badge__dot" aria-hidden="true" />}
      {children}
    </span>
  );
}
