import React from 'react';

const CSS = `
.jrs-slider { display: flex; flex-direction: column; gap: 8px; width: 100%; }
.jrs-slider__head { display: flex; justify-content: space-between; align-items: baseline; }
.jrs-slider__label { font: var(--text-label); color: var(--text-secondary); }
.jrs-slider__val { font: var(--text-mono); font-size: 11px; color: var(--text-muted); }
.jrs-slider__track {
  position: relative; height: 6px; border-radius: var(--r-pill);
  background: var(--ink-700); cursor: pointer; touch-action: none;
}
.jrs-slider__fill { position: absolute; left: 0; top: 0; bottom: 0;
  background: var(--grad-brand); border-radius: var(--r-pill); }
.jrs-slider__thumb {
  position: absolute; top: 50%; width: 16px; height: 16px; border-radius: 50%;
  background: #fff; box-shadow: var(--shadow-sm), 0 0 0 0 var(--brand-soft);
  transform: translate(-50%, -50%) scale(1); transition: box-shadow var(--dur-fast), transform var(--dur-fast) var(--ease-jelly);
}
.jrs-slider__track:hover .jrs-slider__thumb { transform: translate(-50%, -50%) scale(1.15); }
.jrs-slider--active .jrs-slider__thumb { transform: translate(-50%, -50%) scale(1.25); box-shadow: var(--shadow-md), 0 0 0 6px var(--brand-soft); }
.jrs-slider__track:focus-visible { outline: none; }
.jrs-slider__track:focus-visible .jrs-slider__thumb { box-shadow: var(--shadow-md), 0 0 0 6px var(--focus-ring); }
`;

if (typeof document !== 'undefined' && !document.getElementById('jrs-slider-css')) {
  const s = document.createElement('style'); s.id = 'jrs-slider-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

export function Slider({
  value, defaultValue = 50, min = 0, max = 100, step = 1,
  label, showValue = false, format = (v) => `${Math.round(v)}`,
  onChange, className = '', ...rest
}) {
  const isControlled = value != null;
  const [internal, setInternal] = React.useState(defaultValue);
  const v = isControlled ? value : internal;
  const [dragging, setDragging] = React.useState(false);
  const trackRef = React.useRef(null);
  const pct = ((v - min) / (max - min)) * 100;

  const setFromPointer = (clientX) => {
    const el = trackRef.current; if (!el) return;
    const r = el.getBoundingClientRect();
    let ratio = (clientX - r.left) / r.width;
    ratio = Math.max(0, Math.min(1, ratio));
    let next = min + ratio * (max - min);
    next = Math.round(next / step) * step;
    next = Math.max(min, Math.min(max, next));
    if (!isControlled) setInternal(next);
    onChange && onChange(next);
  };

  const onPointerDown = (e) => {
    setDragging(true);
    e.currentTarget.setPointerCapture(e.pointerId);
    setFromPointer(e.clientX);
  };
  const onPointerMove = (e) => { if (dragging) setFromPointer(e.clientX); };
  const onPointerUp = (e) => { setDragging(false); try { e.currentTarget.releasePointerCapture(e.pointerId); } catch (_) {} };
  const onKeyDown = (e) => {
    let next = v;
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') next = Math.min(max, v + step);
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') next = Math.max(min, v - step);
    else return;
    e.preventDefault();
    if (!isControlled) setInternal(next);
    onChange && onChange(next);
  };

  return (
    <div className={['jrs-slider', className].filter(Boolean).join(' ')} {...rest}>
      {(label || showValue) && (
        <div className="jrs-slider__head">
          {label && <span className="jrs-slider__label">{label}</span>}
          {showValue && <span className="jrs-slider__val">{format(v)}</span>}
        </div>
      )}
      <div
        ref={trackRef}
        className={`jrs-slider__track${dragging ? ' jrs-slider--active' : ''}`}
        role="slider" tabIndex={0}
        aria-valuemin={min} aria-valuemax={max} aria-valuenow={v}
        onPointerDown={onPointerDown} onPointerMove={onPointerMove} onPointerUp={onPointerUp}
        onKeyDown={onKeyDown}
      >
        <div className="jrs-slider__fill" style={{ width: `${pct}%` }} />
        <div className="jrs-slider__thumb" style={{ left: `${pct}%` }} />
      </div>
    </div>
  );
}
