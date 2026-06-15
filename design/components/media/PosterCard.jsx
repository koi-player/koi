import React from 'react';

const CSS = `
.jrs-poster {
  position: relative; display: block; width: 168px; flex: none; cursor: pointer;
  border: none; background: none; padding: 0; text-align: left; font: inherit; color: inherit;
}
.jrs-poster--wide { width: 300px; }
.jrs-poster__art {
  position: relative; width: 100%; aspect-ratio: 2 / 3; border-radius: var(--r-lg);
  overflow: hidden; background: var(--surface-2); box-shadow: var(--shadow-md), var(--inset-glass);
  transition: transform var(--dur-base) var(--ease-jelly), box-shadow var(--dur-base) var(--ease-out);
}
.jrs-poster--wide .jrs-poster__art { aspect-ratio: 16 / 9; border-radius: var(--r-lg); }
.jrs-poster__art img { width: 100%; height: 100%; object-fit: cover; display: block; }
.jrs-poster__ph { position: absolute; inset: 0; display: flex; align-items: flex-end; padding: 14px; }
.jrs-poster__ph span { font: var(--fw-extra) 19px/1.1 var(--font-display); color: rgba(255,255,255,0.92);
  letter-spacing: var(--ls-tight); text-shadow: 0 2px 12px rgba(0,0,0,0.5); }
.jrs-poster:hover .jrs-poster__art { transform: translateY(-6px) scale(1.03); box-shadow: var(--shadow-pop); }
.jrs-poster:focus-visible { outline: none; }
.jrs-poster:focus-visible .jrs-poster__art { box-shadow: var(--glow-brand); }

.jrs-poster__overlay {
  position: absolute; inset: 0; display: flex; align-items: center; justify-content: center;
  background: var(--scrim-soft); opacity: 0; transition: opacity var(--dur-base) var(--ease-out);
}
.jrs-poster:hover .jrs-poster__overlay { opacity: 1; }
.jrs-poster__play {
  width: 52px; height: 52px; border-radius: 50%; background: var(--glass-2); color: #fff;
  -webkit-backdrop-filter: var(--blur-md); backdrop-filter: var(--blur-md);
  display: flex; align-items: center; justify-content: center;
  border: 1px solid var(--border-glass); box-shadow: var(--inset-glass);
  transform: scale(0.7); transition: transform var(--dur-base) var(--ease-jelly);
}
.jrs-poster:hover .jrs-poster__play { transform: scale(1); }
.jrs-poster__play svg { width: 22px; height: 22px; margin-left: 2px; }

.jrs-poster__badges { position: absolute; top: 10px; left: 10px; right: 10px; display: flex; justify-content: space-between; gap: 6px; }
.jrs-poster__progress { position: absolute; left: 10px; right: 10px; bottom: 10px; height: 4px; border-radius: var(--r-pill); background: rgba(255,255,255,0.25); overflow: hidden; }
.jrs-poster__progress > i { display: block; height: 100%; background: var(--grad-brand); border-radius: var(--r-pill); }

.jrs-poster__meta { margin-top: 10px; }
.jrs-poster__title { font: var(--text-body-strong); color: var(--text-strong); line-height: 1.3;
  display: -webkit-box; -webkit-line-clamp: 1; -webkit-box-orient: vertical; overflow: hidden; }
.jrs-poster__sub { font: var(--text-sm); color: var(--text-muted); margin-top: 2px;
  display: flex; gap: 7px; align-items: center; }
.jrs-poster__dot { width: 3px; height: 3px; border-radius: 50%; background: var(--text-faint); }
.jrs-poster__rate { color: var(--gold-500); font-weight: var(--fw-semibold); }
`;

const TINTS = [
  ['#7c5cff', '#2f1c6e'], ['#ff4d83', '#5733d4'], ['#38bdf8', '#1f2b6e'],
  ['#2ed47f', '#0f3a44'], ['#ffb020', '#6e2f1c'], ['#a988ff', '#4527a3'],
];

if (typeof document !== 'undefined' && !document.getElementById('jrs-poster-css')) {
  const s = document.createElement('style'); s.id = 'jrs-poster-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

const Play = () => (
  <svg viewBox="0 0 24 24" fill="currentColor"><path d="M8 5v14l11-7z" /></svg>
);

function hash(str = '') { let h = 0; for (let i = 0; i < str.length; i++) h = (h * 31 + str.charCodeAt(i)) | 0; return Math.abs(h); }

export function PosterCard({
  title, year, rating, badge, progress, src, wide = false,
  meta, onClick, className = '', ...rest
}) {
  const [a, b] = TINTS[hash(title) % TINTS.length];
  const cls = ['jrs-poster', wide ? 'jrs-poster--wide' : '', className].filter(Boolean).join(' ');
  const sub = meta || [year, rating != null ? null : null].filter(Boolean);
  return (
    <button className={cls} onClick={onClick} {...rest}>
      <div className="jrs-poster__art">
        {src ? <img src={src} alt={title} /> : (
          <div className="jrs-poster__ph" style={{ background: `radial-gradient(120% 90% at 75% 12%, ${a}, ${b})` }}>
            <span>{title}</span>
          </div>
        )}
        <div className="jrs-poster__badges">
          <span>{badge}</span>
        </div>
        <div className="jrs-poster__overlay"><span className="jrs-poster__play"><Play /></span></div>
        {progress != null && (
          <div className="jrs-poster__progress"><i style={{ width: `${Math.max(0, Math.min(100, progress))}%` }} /></div>
        )}
      </div>
      <div className="jrs-poster__meta">
        <div className="jrs-poster__title">{title}</div>
        <div className="jrs-poster__sub">
          {year && <span>{year}</span>}
          {year && rating != null && <span className="jrs-poster__dot" />}
          {rating != null && <span className="jrs-poster__rate">★ {rating}</span>}
          {meta}
        </div>
      </div>
    </button>
  );
}
