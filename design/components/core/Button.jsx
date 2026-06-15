import React from 'react';

const CSS = `
.jrs-btn {
  --_bg: var(--brand); --_fg: var(--text-on-accent); --_bd: transparent;
  display: inline-flex; align-items: center; justify-content: center; gap: 8px;
  font-family: var(--font-sans); font-weight: var(--fw-semibold);
  border: 1px solid var(--_bd); background: var(--_bg); color: var(--_fg);
  border-radius: var(--r-md); cursor: pointer; white-space: nowrap;
  text-decoration: none; user-select: none; position: relative; isolation: isolate;
  transition: transform var(--dur-fast) var(--ease-jelly),
              background var(--dur-fast) var(--ease-out),
              box-shadow var(--dur-fast) var(--ease-out), filter var(--dur-fast);
}
.jrs-btn:hover { transform: translateY(-1px); }
.jrs-btn:active { transform: translateY(0) scale(0.97); }
.jrs-btn:focus-visible { box-shadow: 0 0 0 3px var(--focus-ring); outline: none; }
.jrs-btn[disabled] { opacity: 0.45; cursor: not-allowed; transform: none; }

.jrs-btn--sm { height: 32px; padding: 0 14px; font-size: var(--fs-sm); border-radius: var(--r-sm); }
.jrs-btn--md { height: 40px; padding: 0 18px; font-size: var(--fs-body); }
.jrs-btn--lg { height: 50px; padding: 0 26px; font-size: var(--fs-lead); border-radius: var(--r-lg); }
.jrs-btn--block { width: 100%; }

.jrs-btn--primary { background: var(--grad-brand); box-shadow: var(--glow-soft), var(--inset-glass); }
.jrs-btn--primary:hover { box-shadow: var(--glow-brand), var(--inset-glass); }
.jrs-btn--secondary { background: var(--surface-2); color: var(--text-strong); border-color: var(--border); box-shadow: var(--inset-glass); }
.jrs-btn--secondary:hover { background: var(--surface-3); border-color: var(--border-strong); }
.jrs-btn--ghost { background: transparent; color: var(--text-secondary); }
.jrs-btn--ghost:hover { background: var(--surface-2); color: var(--text-strong); }
.jrs-btn--glass { background: var(--glass-2); color: var(--text-strong); border-color: var(--border-glass);
  -webkit-backdrop-filter: var(--blur-md); backdrop-filter: var(--blur-md); box-shadow: var(--inset-glass); }
.jrs-btn--glass:hover { background: var(--surface-2); }
.jrs-btn--danger { background: var(--red-500); }
.jrs-btn--danger:hover { background: var(--red-600); }

.jrs-btn__spin { width: 1em; height: 1em; border-radius: 50%;
  border: 2px solid currentColor; border-right-color: transparent;
  animation: jrs-btn-spin 0.6s linear infinite; }
.jrs-btn--loading .jrs-btn__label, .jrs-btn--loading .jrs-btn__ico { opacity: 0; }
.jrs-btn--loading .jrs-btn__spin { position: absolute; }
@keyframes jrs-btn-spin { to { transform: rotate(360deg); } }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-button-css')) {
  const s = document.createElement('style'); s.id = 'jrs-button-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function Button({
  variant = 'primary', size = 'md', icon, iconRight, loading = false,
  fullWidth = false, disabled = false, as = 'button', className = '', children, ...rest
}) {
  const Tag = as;
  const cls = [
    'jrs-btn', `jrs-btn--${variant}`, `jrs-btn--${size}`,
    fullWidth ? 'jrs-btn--block' : '', loading ? 'jrs-btn--loading' : '', className,
  ].filter(Boolean).join(' ');
  return (
    <Tag className={cls} disabled={Tag === 'button' ? (disabled || loading) : undefined} {...rest}>
      {loading && <span className="jrs-btn__spin" aria-hidden="true" />}
      {icon && <span className="jrs-btn__ico" aria-hidden="true">{icon}</span>}
      {children && <span className="jrs-btn__label">{children}</span>}
      {iconRight && <span className="jrs-btn__ico" aria-hidden="true">{iconRight}</span>}
    </Tag>
  );
}
