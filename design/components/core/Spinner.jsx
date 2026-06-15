import React from 'react';

const CSS = `
.jrs-spinner { display: inline-block; flex: none; }
.jrs-spinner svg { display: block; animation: jrs-spin-rot 0.9s linear infinite; }
.jrs-spinner circle { stroke: var(--brand); stroke-linecap: round; fill: none; }
.jrs-spinner__track { stroke: var(--surface-3); }
@keyframes jrs-spin-rot { to { transform: rotate(360deg); } }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-spinner-css')) {
  const s = document.createElement('style'); s.id = 'jrs-spinner-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function Spinner({ size = 24, stroke = 3, className = '', ...rest }) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  return (
    <span className={['jrs-spinner', className].filter(Boolean).join(' ')} role="status" aria-label="Loading" {...rest}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle className="jrs-spinner__track" cx={size / 2} cy={size / 2} r={r} strokeWidth={stroke} />
        <circle cx={size / 2} cy={size / 2} r={r} strokeWidth={stroke}
          strokeDasharray={`${c * 0.28} ${c}`} />
      </svg>
    </span>
  );
}
