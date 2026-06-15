import React from 'react';

const CSS = `
.jrs-switch { display: inline-flex; align-items: center; gap: 10px; cursor: pointer; user-select: none; }
.jrs-switch__track {
  position: relative; width: 44px; height: 26px; flex: none;
  background: var(--ink-700); border-radius: var(--r-pill);
  border: 1px solid var(--border-soft); transition: background var(--dur-base) var(--ease-out);
}
.jrs-switch__thumb {
  position: absolute; top: 2px; left: 2px; width: 20px; height: 20px;
  border-radius: 50%; background: var(--ink-200); box-shadow: var(--shadow-sm);
  transition: transform var(--dur-base) var(--ease-jelly), background var(--dur-fast), width var(--dur-fast) var(--ease-jelly);
}
.jrs-switch input { position: absolute; opacity: 0; width: 0; height: 0; }
.jrs-switch input:checked + .jrs-switch__track { background: var(--grad-brand); border-color: transparent; }
.jrs-switch input:checked + .jrs-switch__track .jrs-switch__thumb { transform: translateX(18px); background: #fff; }
.jrs-switch:active .jrs-switch__thumb { width: 24px; }
.jrs-switch input:focus-visible + .jrs-switch__track { box-shadow: 0 0 0 3px var(--focus-ring); }
.jrs-switch__label { font: var(--text-body); color: var(--text-default); }
.jrs-switch--disabled { opacity: 0.45; cursor: not-allowed; }
.jrs-switch--sm .jrs-switch__track { width: 36px; height: 21px; }
.jrs-switch--sm .jrs-switch__thumb { width: 15px; height: 15px; }
.jrs-switch--sm input:checked + .jrs-switch__track .jrs-switch__thumb { transform: translateX(15px); }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-switch-css')) {
  const s = document.createElement('style'); s.id = 'jrs-switch-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function Switch({ label, size = 'md', disabled = false, className = '', ...rest }) {
  const cls = [
    'jrs-switch', size === 'sm' ? 'jrs-switch--sm' : '', disabled ? 'jrs-switch--disabled' : '', className,
  ].filter(Boolean).join(' ');
  return (
    <label className={cls}>
      <input type="checkbox" disabled={disabled} {...rest} />
      <span className="jrs-switch__track"><span className="jrs-switch__thumb" /></span>
      {label && <span className="jrs-switch__label">{label}</span>}
    </label>
  );
}
