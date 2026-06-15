import React from 'react';

const CSS = `
.jrs-iconbtn {
  display: inline-flex; align-items: center; justify-content: center;
  border: 1px solid transparent; cursor: pointer; color: var(--text-secondary);
  background: transparent; border-radius: var(--r-md); flex: none;
  transition: transform var(--dur-fast) var(--ease-jelly),
              background var(--dur-fast) var(--ease-out), color var(--dur-fast);
}
.jrs-iconbtn svg { width: 1.15em; height: 1.15em; display: block; }
.jrs-iconbtn:hover { transform: translateY(-1px); color: var(--text-strong); }
.jrs-iconbtn:active { transform: scale(0.9); }
.jrs-iconbtn:focus-visible { box-shadow: 0 0 0 3px var(--focus-ring); outline: none; }
.jrs-iconbtn[disabled] { opacity: 0.4; cursor: not-allowed; }
.jrs-iconbtn--round { border-radius: var(--r-pill); }

.jrs-iconbtn--sm { width: 32px; height: 32px; font-size: 16px; }
.jrs-iconbtn--md { width: 40px; height: 40px; font-size: 19px; }
.jrs-iconbtn--lg { width: 52px; height: 52px; font-size: 24px; }

.jrs-iconbtn--ghost:hover { background: var(--surface-2); }
.jrs-iconbtn--solid { background: var(--surface-2); color: var(--text-strong); border-color: var(--border-soft); box-shadow: var(--inset-glass); }
.jrs-iconbtn--solid:hover { background: var(--surface-3); }
.jrs-iconbtn--glass { background: var(--glass-2); color: var(--text-strong); border-color: var(--border-glass);
  -webkit-backdrop-filter: var(--blur-md); backdrop-filter: var(--blur-md); box-shadow: var(--inset-glass); }
.jrs-iconbtn--glass:hover { background: var(--surface-2); }
.jrs-iconbtn--brand { background: var(--grad-brand); color: #fff; box-shadow: var(--glow-soft), var(--inset-glass); }
.jrs-iconbtn--brand:hover { box-shadow: var(--glow-brand), var(--inset-glass); }
.jrs-iconbtn--active { color: var(--violet-300); background: var(--brand-soft); }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-iconbtn-css')) {
  const s = document.createElement('style'); s.id = 'jrs-iconbtn-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function IconButton({
  variant = 'ghost', size = 'md', round = false, active = false,
  label, className = '', children, ...rest
}) {
  const cls = [
    'jrs-iconbtn', `jrs-iconbtn--${variant}`, `jrs-iconbtn--${size}`,
    round ? 'jrs-iconbtn--round' : '', active ? 'jrs-iconbtn--active' : '', className,
  ].filter(Boolean).join(' ');
  return (
    <button className={cls} aria-label={label} title={label} {...rest}>
      {children}
    </button>
  );
}
