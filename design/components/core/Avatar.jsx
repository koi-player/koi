import React from 'react';

const CSS = `
.jrs-avatar {
  display: inline-flex; align-items: center; justify-content: center;
  border-radius: var(--r-pill); overflow: hidden; flex: none; position: relative;
  font-family: var(--font-display); font-weight: var(--fw-bold); color: #fff;
  background: var(--grad-brand); box-shadow: var(--inset-glass); user-select: none;
}
.jrs-avatar img { width: 100%; height: 100%; object-fit: cover; display: block; }
.jrs-avatar--sm { width: 28px; height: 28px; font-size: 11px; }
.jrs-avatar--md { width: 38px; height: 38px; font-size: 14px; }
.jrs-avatar--lg { width: 52px; height: 52px; font-size: 19px; }
.jrs-avatar--xl { width: 76px; height: 76px; font-size: 28px; }
.jrs-avatar--ring { box-shadow: 0 0 0 2px var(--bg-app), 0 0 0 4px var(--brand); }
.jrs-avatar__status { position: absolute; right: -1px; bottom: -1px;
  width: 30%; height: 30%; border-radius: 50%; border: 2px solid var(--bg-app); background: var(--green-500); }
`;

const PALETTE = ['var(--grad-brand)', 'linear-gradient(135deg,#ff6f9c,#e6356d)',
  'linear-gradient(135deg,#38bdf8,#1aa0e0)', 'linear-gradient(135deg,#2ed47f,#1faa64)',
  'linear-gradient(135deg,#ffd95e,#d9a900)'];

if (typeof document !== 'undefined' && !document.getElementById('jrs-avatar-css')) {
  const s = document.createElement('style'); s.id = 'jrs-avatar-css'; s.textContent = CSS;
  document.head.appendChild(s);
}

function initials(name = '') {
  return name.trim().split(/\s+/).slice(0, 2).map(w => w[0] || '').join('').toUpperCase();
}

export function Avatar({ name = '', src, size = 'md', ring = false, status = false, className = '', style, ...rest }) {
  const cls = ['jrs-avatar', `jrs-avatar--${size}`, ring ? 'jrs-avatar--ring' : '', className].filter(Boolean).join(' ');
  const tint = PALETTE[(name.charCodeAt(0) || 0) % PALETTE.length];
  return (
    <span className={cls} style={{ background: src ? undefined : tint, ...style }} {...rest}>
      {src ? <img src={src} alt={name} /> : initials(name)}
      {status && <span className="jrs-avatar__status" />}
    </span>
  );
}
