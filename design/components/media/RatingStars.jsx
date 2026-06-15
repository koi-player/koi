import React from 'react';

const CSS = `
.jrs-stars { display: inline-flex; align-items: center; gap: 8px; }
.jrs-stars__row { position: relative; display: inline-flex; }
.jrs-stars__base { display: inline-flex; color: var(--ink-600); }
.jrs-stars__fill { position: absolute; inset: 0; display: inline-flex; color: var(--gold-500); overflow: hidden; white-space: nowrap; }
.jrs-stars svg { width: 1em; height: 1em; display: block; }
.jrs-stars--sm { font-size: 14px; }
.jrs-stars--md { font-size: 18px; }
.jrs-stars--lg { font-size: 24px; }
.jrs-stars__num { font: var(--fw-bold) var(--fs-sm)/1 var(--font-sans); color: var(--text-secondary); }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-stars-css')) {
  const s = document.createElement('style'); s.id = 'jrs-stars-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

const Star = () => (
  <svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2.5l2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 18.9 6.1 20.5l1.2-6.5L2.5 9.4l6.6-.9z" /></svg>
);

export function RatingStars({ value = 0, max = 5, outOf, size = 'md', showValue = false, className = '', ...rest }) {
  // outOf lets you pass a 10-point score; we normalize to `max` stars.
  const norm = outOf ? (value / outOf) * max : value;
  const clamped = Math.max(0, Math.min(max, norm));
  const cls = ['jrs-stars', `jrs-stars--${size}`, className].filter(Boolean).join(' ');
  const stars = Array.from({ length: max });
  return (
    <span className={cls} {...rest}>
      <span className="jrs-stars__row" aria-label={`${clamped.toFixed(1)} of ${max} stars`}>
        <span className="jrs-stars__base">{stars.map((_, i) => <Star key={i} />)}</span>
        <span className="jrs-stars__fill" style={{ width: `${(clamped / max) * 100}%` }}>
          {stars.map((_, i) => <Star key={i} />)}
        </span>
      </span>
      {showValue && <span className="jrs-stars__num">{outOf ? value.toFixed(1) : clamped.toFixed(1)}</span>}
    </span>
  );
}
