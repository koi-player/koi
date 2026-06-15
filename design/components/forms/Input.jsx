import React from 'react';

const CSS = `
.jrs-field { display: inline-flex; flex-direction: column; gap: 6px; }
.jrs-field--block { display: flex; }
.jrs-field__label { font: var(--text-label); color: var(--text-secondary); padding-left: 2px; }
.jrs-input {
  display: flex; align-items: center; gap: 9px;
  background: var(--bg-well); border: 1px solid var(--border-soft);
  border-radius: var(--r-md); padding: 0 14px; height: 42px;
  transition: border-color var(--dur-fast) var(--ease-out), box-shadow var(--dur-fast) var(--ease-out), background var(--dur-fast);
}
.jrs-input:hover { border-color: var(--border); }
.jrs-input:focus-within { border-color: var(--violet-600); box-shadow: 0 0 0 3px var(--focus-ring); background: var(--surface-1); }
.jrs-input--sm { height: 34px; border-radius: var(--r-sm); }
.jrs-input--pill { border-radius: var(--r-pill); padding: 0 18px; }
.jrs-input__icon { color: var(--text-faint); display: inline-flex; flex: none; }
.jrs-input__icon svg { width: 17px; height: 17px; display: block; }
.jrs-input:focus-within .jrs-input__icon { color: var(--violet-300); }
.jrs-input input {
  flex: 1; min-width: 0; background: none; border: none; outline: none;
  color: var(--text-default); font: var(--text-body); padding: 0;
}
.jrs-input input::placeholder { color: var(--text-faint); }
.jrs-input--invalid { border-color: var(--red-500); }
.jrs-input--invalid:focus-within { box-shadow: 0 0 0 3px rgba(255,90,95,0.4); }
.jrs-field__hint { font: var(--text-sm); color: var(--text-faint); padding-left: 2px; }
.jrs-field__hint--err { color: var(--red-500); }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-input-css')) {
  const s = document.createElement('style'); s.id = 'jrs-input-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function Input({
  label, hint, error, icon, iconRight, size = 'md', pill = false,
  fullWidth = false, className = '', id, ...rest
}) {
  const fieldCls = ['jrs-field', fullWidth ? 'jrs-field--block' : '', className].filter(Boolean).join(' ');
  const boxCls = [
    'jrs-input', size === 'sm' ? 'jrs-input--sm' : '', pill ? 'jrs-input--pill' : '',
    error ? 'jrs-input--invalid' : '',
  ].filter(Boolean).join(' ');
  return (
    <label className={fieldCls} htmlFor={id}>
      {label && <span className="jrs-field__label">{label}</span>}
      <span className={boxCls}>
        {icon && <span className="jrs-input__icon">{icon}</span>}
        <input id={id} {...rest} />
        {iconRight && <span className="jrs-input__icon">{iconRight}</span>}
      </span>
      {(hint || error) && (
        <span className={`jrs-field__hint${error ? ' jrs-field__hint--err' : ''}`}>{error || hint}</span>
      )}
    </label>
  );
}
