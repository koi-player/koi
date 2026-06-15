import React from 'react';

const CSS = `
.jrs-prog { display: flex; align-items: center; gap: 12px; width: 100%; }
.jrs-prog__time { font: var(--text-mono); font-size: 12px; color: var(--text-secondary); flex: none; min-width: 52px; }
.jrs-prog__time--end { text-align: right; color: var(--text-muted); }
.jrs-prog__track {
  position: relative; flex: 1; height: 6px; border-radius: var(--r-pill);
  background: rgba(255,255,255,0.16); cursor: pointer; touch-action: none;
}
.jrs-prog--slim .jrs-prog__track { height: 4px; }
.jrs-prog__buf { position: absolute; left: 0; top: 0; bottom: 0; background: rgba(255,255,255,0.22); border-radius: var(--r-pill); }
.jrs-prog__fill { position: absolute; left: 0; top: 0; bottom: 0; background: var(--grad-brand); border-radius: var(--r-pill); }
.jrs-prog__thumb {
  position: absolute; top: 50%; width: 14px; height: 14px; border-radius: 50%; background: #fff;
  box-shadow: var(--shadow-sm); transform: translate(-50%, -50%) scale(0);
  transition: transform var(--dur-fast) var(--ease-jelly);
}
.jrs-prog--interactive .jrs-prog__track:hover .jrs-prog__thumb,
.jrs-prog--dragging .jrs-prog__thumb { transform: translate(-50%, -50%) scale(1); }
.jrs-prog--interactive .jrs-prog__track:hover { height: 8px; }
.jrs-prog__track:focus-visible { outline: none; }
.jrs-prog__track:focus-visible .jrs-prog__thumb { transform: translate(-50%, -50%) scale(1); box-shadow: 0 0 0 4px var(--focus-ring); }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-prog-css')) {
  const s = document.createElement('style'); s.id = 'jrs-prog-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

function fmt(sec) {
  if (sec == null || isNaN(sec)) return '0:00';
  sec = Math.max(0, Math.floor(sec));
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}` : `${m}:${String(s).padStart(2, '0')}`;
}

export function PlayProgress({
  value = 0, buffered, duration, interactive = false, slim = false,
  showTime = false, onSeek, className = '', ...rest
}) {
  const [drag, setDrag] = React.useState(false);
  const trackRef = React.useRef(null);
  const pct = Math.max(0, Math.min(100, value));

  const ratioFrom = (clientX) => {
    const el = trackRef.current; if (!el) return 0;
    const r = el.getBoundingClientRect();
    return Math.max(0, Math.min(1, (clientX - r.left) / r.width));
  };
  const down = (e) => { if (!interactive) return; setDrag(true); e.currentTarget.setPointerCapture(e.pointerId); onSeek && onSeek(ratioFrom(e.clientX) * 100); };
  const move = (e) => { if (drag) onSeek && onSeek(ratioFrom(e.clientX) * 100); };
  const up = (e) => { setDrag(false); try { e.currentTarget.releasePointerCapture(e.pointerId); } catch (_) {} };

  const cls = [
    'jrs-prog', slim ? 'jrs-prog--slim' : '', interactive ? 'jrs-prog--interactive' : '',
    drag ? 'jrs-prog--dragging' : '', className,
  ].filter(Boolean).join(' ');
  const cur = duration ? (pct / 100) * duration : null;

  return (
    <div className={cls} {...rest}>
      {showTime && <span className="jrs-prog__time">{fmt(cur)}</span>}
      <div ref={trackRef} className="jrs-prog__track"
        role={interactive ? 'slider' : 'progressbar'} tabIndex={interactive ? 0 : undefined}
        aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}
        onPointerDown={down} onPointerMove={move} onPointerUp={up}>
        {buffered != null && <div className="jrs-prog__buf" style={{ width: `${Math.min(100, buffered)}%` }} />}
        <div className="jrs-prog__fill" style={{ width: `${pct}%` }} />
        <div className="jrs-prog__thumb" style={{ left: `${pct}%` }} />
      </div>
      {showTime && <span className="jrs-prog__time jrs-prog__time--end">{duration ? '-' + fmt(duration - cur) : ''}</span>}
    </div>
  );
}
