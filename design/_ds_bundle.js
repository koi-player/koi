/* @ds-bundle: {"format":3,"namespace":"JellyRSDesignSystem_4503c1","components":[{"name":"Avatar","sourcePath":"components/core/Avatar.jsx"},{"name":"Badge","sourcePath":"components/core/Badge.jsx"},{"name":"Button","sourcePath":"components/core/Button.jsx"},{"name":"IconButton","sourcePath":"components/core/IconButton.jsx"},{"name":"Spinner","sourcePath":"components/core/Spinner.jsx"},{"name":"Tag","sourcePath":"components/core/Tag.jsx"},{"name":"Input","sourcePath":"components/forms/Input.jsx"},{"name":"Slider","sourcePath":"components/forms/Slider.jsx"},{"name":"Switch","sourcePath":"components/forms/Switch.jsx"},{"name":"PlayProgress","sourcePath":"components/media/PlayProgress.jsx"},{"name":"PosterCard","sourcePath":"components/media/PosterCard.jsx"},{"name":"RatingStars","sourcePath":"components/media/RatingStars.jsx"}],"sourceHashes":{"components/core/Avatar.jsx":"ac5b509c6d2a","components/core/Badge.jsx":"e15bd690a3eb","components/core/Button.jsx":"ad945e6dd2b0","components/core/IconButton.jsx":"96cff21e817e","components/core/Spinner.jsx":"7517246a7c0b","components/core/Tag.jsx":"a7fe1646d4f1","components/forms/Input.jsx":"4ea74978703e","components/forms/Slider.jsx":"b1be2f2a05a9","components/forms/Switch.jsx":"a100c6667af7","components/media/PlayProgress.jsx":"6159acb603fa","components/media/PosterCard.jsx":"563030175902","components/media/RatingStars.jsx":"4ae0cfc9b08e","ui_kits/jellyrs-desktop/DetailScreen.js":"ef2b529c88a7","ui_kits/jellyrs-desktop/Home.js":"8c126b531579","ui_kits/jellyrs-desktop/LibraryScreen.js":"c8f6e0543327","ui_kits/jellyrs-desktop/PlayerScreen.js":"33059156ed8d","ui_kits/jellyrs-desktop/Sidebar.js":"ffd16bb92bc8","ui_kits/jellyrs-desktop/TopBar.js":"7171d32d5224","ui_kits/jellyrs-desktop/app.js":"2af109d78e6e","ui_kits/jellyrs-desktop/data.js":"5fdf9bc2459b"},"inlinedExternals":[],"unexposedExports":[]} */

(() => {

const __ds_ns = (window.JellyRSDesignSystem_4503c1 = window.JellyRSDesignSystem_4503c1 || {});

const __ds_scope = {};

(__ds_ns.__errors = __ds_ns.__errors || []);

// components/core/Avatar.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
const PALETTE = ['var(--grad-brand)', 'linear-gradient(135deg,#ff6f9c,#e6356d)', 'linear-gradient(135deg,#38bdf8,#1aa0e0)', 'linear-gradient(135deg,#2ed47f,#1faa64)', 'linear-gradient(135deg,#ffd95e,#d9a900)'];
if (typeof document !== 'undefined' && !document.getElementById('jrs-avatar-css')) {
  const s = document.createElement('style');
  s.id = 'jrs-avatar-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function initials(name = '') {
  return name.trim().split(/\s+/).slice(0, 2).map(w => w[0] || '').join('').toUpperCase();
}
function Avatar({
  name = '',
  src,
  size = 'md',
  ring = false,
  status = false,
  className = '',
  style,
  ...rest
}) {
  const cls = ['jrs-avatar', `jrs-avatar--${size}`, ring ? 'jrs-avatar--ring' : '', className].filter(Boolean).join(' ');
  const tint = PALETTE[(name.charCodeAt(0) || 0) % PALETTE.length];
  return /*#__PURE__*/React.createElement("span", _extends({
    className: cls,
    style: {
      background: src ? undefined : tint,
      ...style
    }
  }, rest), src ? /*#__PURE__*/React.createElement("img", {
    src: src,
    alt: name
  }) : initials(name), status && /*#__PURE__*/React.createElement("span", {
    className: "jrs-avatar__status"
  }));
}
Object.assign(__ds_scope, { Avatar });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/Avatar.jsx", error: String((e && e.message) || e) }); }

// components/core/Badge.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const CSS = `
.jrs-badge {
  display: inline-flex; align-items: center; gap: 5px;
  font-family: var(--font-sans); font-weight: var(--fw-bold);
  font-size: var(--fs-micro); letter-spacing: var(--ls-wide); text-transform: uppercase;
  padding: 4px 9px; border-radius: var(--r-pill); line-height: 1; white-space: nowrap;
  border: 1px solid transparent;
}
.jrs-badge--lg { font-size: var(--fs-xs); padding: 6px 12px; }
.jrs-badge__dot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
.jrs-badge--live .jrs-badge__dot { animation: jrs-badge-pulse 1.4s var(--ease-in-out) infinite; }
@keyframes jrs-badge-pulse { 50% { opacity: 0.35; transform: scale(0.7); } }

.jrs-badge--neutral { background: var(--surface-3); color: var(--text-secondary); border-color: var(--border-soft); }
.jrs-badge--brand   { background: var(--brand-soft); color: var(--violet-300); }
.jrs-badge--solid   { background: var(--grad-brand); color: #fff; box-shadow: var(--inset-glass); }
.jrs-badge--success { background: rgba(46,212,127,0.16); color: var(--green-500); }
.jrs-badge--warning { background: rgba(255,176,32,0.16); color: var(--amber-500); }
.jrs-badge--danger  { background: rgba(255,90,95,0.16); color: var(--red-500); }
.jrs-badge--live    { background: rgba(255,77,131,0.18); color: var(--berry-400); }
.jrs-badge--rating  { background: rgba(245,197,24,0.16); color: var(--gold-500); }
.jrs-badge--hdr     { background: linear-gradient(135deg,#ffd95e,#f5c518); color: #1a1d2a; }
.jrs-badge--quality { background: var(--ink-1000); color: var(--text-default); border-color: var(--border); font-family: var(--font-mono); letter-spacing: 0; }
`;
if (typeof document !== 'undefined' && !document.getElementById('jrs-badge-css')) {
  const s = document.createElement('style');
  s.id = 'jrs-badge-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function Badge({
  tone = 'neutral',
  size = 'md',
  dot = false,
  className = '',
  children,
  ...rest
}) {
  const cls = ['jrs-badge', `jrs-badge--${tone}`, size === 'lg' ? 'jrs-badge--lg' : '', className].filter(Boolean).join(' ');
  return /*#__PURE__*/React.createElement("span", _extends({
    className: cls
  }, rest), (dot || tone === 'live') && /*#__PURE__*/React.createElement("span", {
    className: "jrs-badge__dot",
    "aria-hidden": "true"
  }), children);
}
Object.assign(__ds_scope, { Badge });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/Badge.jsx", error: String((e && e.message) || e) }); }

// components/core/Button.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-button-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function Button({
  variant = 'primary',
  size = 'md',
  icon,
  iconRight,
  loading = false,
  fullWidth = false,
  disabled = false,
  as = 'button',
  className = '',
  children,
  ...rest
}) {
  const Tag = as;
  const cls = ['jrs-btn', `jrs-btn--${variant}`, `jrs-btn--${size}`, fullWidth ? 'jrs-btn--block' : '', loading ? 'jrs-btn--loading' : '', className].filter(Boolean).join(' ');
  return /*#__PURE__*/React.createElement(Tag, _extends({
    className: cls,
    disabled: Tag === 'button' ? disabled || loading : undefined
  }, rest), loading && /*#__PURE__*/React.createElement("span", {
    className: "jrs-btn__spin",
    "aria-hidden": "true"
  }), icon && /*#__PURE__*/React.createElement("span", {
    className: "jrs-btn__ico",
    "aria-hidden": "true"
  }, icon), children && /*#__PURE__*/React.createElement("span", {
    className: "jrs-btn__label"
  }, children), iconRight && /*#__PURE__*/React.createElement("span", {
    className: "jrs-btn__ico",
    "aria-hidden": "true"
  }, iconRight));
}
Object.assign(__ds_scope, { Button });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/Button.jsx", error: String((e && e.message) || e) }); }

// components/core/IconButton.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-iconbtn-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function IconButton({
  variant = 'ghost',
  size = 'md',
  round = false,
  active = false,
  label,
  className = '',
  children,
  ...rest
}) {
  const cls = ['jrs-iconbtn', `jrs-iconbtn--${variant}`, `jrs-iconbtn--${size}`, round ? 'jrs-iconbtn--round' : '', active ? 'jrs-iconbtn--active' : '', className].filter(Boolean).join(' ');
  return /*#__PURE__*/React.createElement("button", _extends({
    className: cls,
    "aria-label": label,
    title: label
  }, rest), children);
}
Object.assign(__ds_scope, { IconButton });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/IconButton.jsx", error: String((e && e.message) || e) }); }

// components/core/Spinner.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const CSS = `
.jrs-spinner { display: inline-block; flex: none; }
.jrs-spinner svg { display: block; animation: jrs-spin-rot 0.9s linear infinite; }
.jrs-spinner circle { stroke: var(--brand); stroke-linecap: round; fill: none; }
.jrs-spinner__track { stroke: var(--surface-3); }
@keyframes jrs-spin-rot { to { transform: rotate(360deg); } }
`;
if (typeof document !== 'undefined' && !document.getElementById('jrs-spinner-css')) {
  const s = document.createElement('style');
  s.id = 'jrs-spinner-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function Spinner({
  size = 24,
  stroke = 3,
  className = '',
  ...rest
}) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  return /*#__PURE__*/React.createElement("span", _extends({
    className: ['jrs-spinner', className].filter(Boolean).join(' '),
    role: "status",
    "aria-label": "Loading"
  }, rest), /*#__PURE__*/React.createElement("svg", {
    width: size,
    height: size,
    viewBox: `0 0 ${size} ${size}`
  }, /*#__PURE__*/React.createElement("circle", {
    className: "jrs-spinner__track",
    cx: size / 2,
    cy: size / 2,
    r: r,
    strokeWidth: stroke
  }), /*#__PURE__*/React.createElement("circle", {
    cx: size / 2,
    cy: size / 2,
    r: r,
    strokeWidth: stroke,
    strokeDasharray: `${c * 0.28} ${c}`
  })));
}
Object.assign(__ds_scope, { Spinner });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/Spinner.jsx", error: String((e && e.message) || e) }); }

// components/core/Tag.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const CSS = `
.jrs-tag {
  display: inline-flex; align-items: center; gap: 6px;
  font-family: var(--font-sans); font-weight: var(--fw-medium); font-size: var(--fs-sm);
  color: var(--text-secondary); background: var(--surface-2);
  border: 1px solid var(--border-soft); border-radius: var(--r-pill);
  padding: 5px 12px; line-height: 1; white-space: nowrap;
  transition: background var(--dur-fast) var(--ease-out), color var(--dur-fast), border-color var(--dur-fast), transform var(--dur-fast) var(--ease-jelly);
}
.jrs-tag--clickable { cursor: pointer; }
.jrs-tag--clickable:hover { background: var(--surface-3); color: var(--text-strong); border-color: var(--border); transform: translateY(-1px); }
.jrs-tag--selected { background: var(--brand-soft); color: var(--violet-200); border-color: var(--violet-700); }
.jrs-tag__x { display: inline-flex; cursor: pointer; opacity: 0.7; margin-right: -3px; border: none; background: none; color: inherit; padding: 0; }
.jrs-tag__x:hover { opacity: 1; }
.jrs-tag__x svg { width: 13px; height: 13px; display: block; }
`;
if (typeof document !== 'undefined' && !document.getElementById('jrs-tag-css')) {
  const s = document.createElement('style');
  s.id = 'jrs-tag-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
const Close = () => /*#__PURE__*/React.createElement("svg", {
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: "2.4",
  strokeLinecap: "round"
}, /*#__PURE__*/React.createElement("path", {
  d: "M5 5l14 14M19 5L5 19"
}));
function Tag({
  selected = false,
  onRemove,
  onClick,
  className = '',
  children,
  ...rest
}) {
  const clickable = !!onClick;
  const cls = ['jrs-tag', clickable ? 'jrs-tag--clickable' : '', selected ? 'jrs-tag--selected' : '', className].filter(Boolean).join(' ');
  return /*#__PURE__*/React.createElement("span", _extends({
    className: cls,
    onClick: onClick
  }, rest), children, onRemove && /*#__PURE__*/React.createElement("button", {
    className: "jrs-tag__x",
    "aria-label": "Remove",
    onClick: e => {
      e.stopPropagation();
      onRemove(e);
    }
  }, /*#__PURE__*/React.createElement(Close, null)));
}
Object.assign(__ds_scope, { Tag });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/Tag.jsx", error: String((e && e.message) || e) }); }

// components/forms/Input.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-input-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function Input({
  label,
  hint,
  error,
  icon,
  iconRight,
  size = 'md',
  pill = false,
  fullWidth = false,
  className = '',
  id,
  ...rest
}) {
  const fieldCls = ['jrs-field', fullWidth ? 'jrs-field--block' : '', className].filter(Boolean).join(' ');
  const boxCls = ['jrs-input', size === 'sm' ? 'jrs-input--sm' : '', pill ? 'jrs-input--pill' : '', error ? 'jrs-input--invalid' : ''].filter(Boolean).join(' ');
  return /*#__PURE__*/React.createElement("label", {
    className: fieldCls,
    htmlFor: id
  }, label && /*#__PURE__*/React.createElement("span", {
    className: "jrs-field__label"
  }, label), /*#__PURE__*/React.createElement("span", {
    className: boxCls
  }, icon && /*#__PURE__*/React.createElement("span", {
    className: "jrs-input__icon"
  }, icon), /*#__PURE__*/React.createElement("input", _extends({
    id: id
  }, rest)), iconRight && /*#__PURE__*/React.createElement("span", {
    className: "jrs-input__icon"
  }, iconRight)), (hint || error) && /*#__PURE__*/React.createElement("span", {
    className: `jrs-field__hint${error ? ' jrs-field__hint--err' : ''}`
  }, error || hint));
}
Object.assign(__ds_scope, { Input });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Input.jsx", error: String((e && e.message) || e) }); }

// components/forms/Slider.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-slider-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function Slider({
  value,
  defaultValue = 50,
  min = 0,
  max = 100,
  step = 1,
  label,
  showValue = false,
  format = v => `${Math.round(v)}`,
  onChange,
  className = '',
  ...rest
}) {
  const isControlled = value != null;
  const [internal, setInternal] = React.useState(defaultValue);
  const v = isControlled ? value : internal;
  const [dragging, setDragging] = React.useState(false);
  const trackRef = React.useRef(null);
  const pct = (v - min) / (max - min) * 100;
  const setFromPointer = clientX => {
    const el = trackRef.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    let ratio = (clientX - r.left) / r.width;
    ratio = Math.max(0, Math.min(1, ratio));
    let next = min + ratio * (max - min);
    next = Math.round(next / step) * step;
    next = Math.max(min, Math.min(max, next));
    if (!isControlled) setInternal(next);
    onChange && onChange(next);
  };
  const onPointerDown = e => {
    setDragging(true);
    e.currentTarget.setPointerCapture(e.pointerId);
    setFromPointer(e.clientX);
  };
  const onPointerMove = e => {
    if (dragging) setFromPointer(e.clientX);
  };
  const onPointerUp = e => {
    setDragging(false);
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch (_) {}
  };
  const onKeyDown = e => {
    let next = v;
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') next = Math.min(max, v + step);else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') next = Math.max(min, v - step);else return;
    e.preventDefault();
    if (!isControlled) setInternal(next);
    onChange && onChange(next);
  };
  return /*#__PURE__*/React.createElement("div", _extends({
    className: ['jrs-slider', className].filter(Boolean).join(' ')
  }, rest), (label || showValue) && /*#__PURE__*/React.createElement("div", {
    className: "jrs-slider__head"
  }, label && /*#__PURE__*/React.createElement("span", {
    className: "jrs-slider__label"
  }, label), showValue && /*#__PURE__*/React.createElement("span", {
    className: "jrs-slider__val"
  }, format(v))), /*#__PURE__*/React.createElement("div", {
    ref: trackRef,
    className: `jrs-slider__track${dragging ? ' jrs-slider--active' : ''}`,
    role: "slider",
    tabIndex: 0,
    "aria-valuemin": min,
    "aria-valuemax": max,
    "aria-valuenow": v,
    onPointerDown: onPointerDown,
    onPointerMove: onPointerMove,
    onPointerUp: onPointerUp,
    onKeyDown: onKeyDown
  }, /*#__PURE__*/React.createElement("div", {
    className: "jrs-slider__fill",
    style: {
      width: `${pct}%`
    }
  }), /*#__PURE__*/React.createElement("div", {
    className: "jrs-slider__thumb",
    style: {
      left: `${pct}%`
    }
  })));
}
Object.assign(__ds_scope, { Slider });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Slider.jsx", error: String((e && e.message) || e) }); }

// components/forms/Switch.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-switch-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function Switch({
  label,
  size = 'md',
  disabled = false,
  className = '',
  ...rest
}) {
  const cls = ['jrs-switch', size === 'sm' ? 'jrs-switch--sm' : '', disabled ? 'jrs-switch--disabled' : '', className].filter(Boolean).join(' ');
  return /*#__PURE__*/React.createElement("label", {
    className: cls
  }, /*#__PURE__*/React.createElement("input", _extends({
    type: "checkbox",
    disabled: disabled
  }, rest)), /*#__PURE__*/React.createElement("span", {
    className: "jrs-switch__track"
  }, /*#__PURE__*/React.createElement("span", {
    className: "jrs-switch__thumb"
  })), label && /*#__PURE__*/React.createElement("span", {
    className: "jrs-switch__label"
  }, label));
}
Object.assign(__ds_scope, { Switch });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Switch.jsx", error: String((e && e.message) || e) }); }

// components/media/PlayProgress.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-prog-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
function fmt(sec) {
  if (sec == null || isNaN(sec)) return '0:00';
  sec = Math.max(0, Math.floor(sec));
  const h = Math.floor(sec / 3600),
    m = Math.floor(sec % 3600 / 60),
    s = sec % 60;
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}` : `${m}:${String(s).padStart(2, '0')}`;
}
function PlayProgress({
  value = 0,
  buffered,
  duration,
  interactive = false,
  slim = false,
  showTime = false,
  onSeek,
  className = '',
  ...rest
}) {
  const [drag, setDrag] = React.useState(false);
  const trackRef = React.useRef(null);
  const pct = Math.max(0, Math.min(100, value));
  const ratioFrom = clientX => {
    const el = trackRef.current;
    if (!el) return 0;
    const r = el.getBoundingClientRect();
    return Math.max(0, Math.min(1, (clientX - r.left) / r.width));
  };
  const down = e => {
    if (!interactive) return;
    setDrag(true);
    e.currentTarget.setPointerCapture(e.pointerId);
    onSeek && onSeek(ratioFrom(e.clientX) * 100);
  };
  const move = e => {
    if (drag) onSeek && onSeek(ratioFrom(e.clientX) * 100);
  };
  const up = e => {
    setDrag(false);
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch (_) {}
  };
  const cls = ['jrs-prog', slim ? 'jrs-prog--slim' : '', interactive ? 'jrs-prog--interactive' : '', drag ? 'jrs-prog--dragging' : '', className].filter(Boolean).join(' ');
  const cur = duration ? pct / 100 * duration : null;
  return /*#__PURE__*/React.createElement("div", _extends({
    className: cls
  }, rest), showTime && /*#__PURE__*/React.createElement("span", {
    className: "jrs-prog__time"
  }, fmt(cur)), /*#__PURE__*/React.createElement("div", {
    ref: trackRef,
    className: "jrs-prog__track",
    role: interactive ? 'slider' : 'progressbar',
    tabIndex: interactive ? 0 : undefined,
    "aria-valuenow": Math.round(pct),
    "aria-valuemin": 0,
    "aria-valuemax": 100,
    onPointerDown: down,
    onPointerMove: move,
    onPointerUp: up
  }, buffered != null && /*#__PURE__*/React.createElement("div", {
    className: "jrs-prog__buf",
    style: {
      width: `${Math.min(100, buffered)}%`
    }
  }), /*#__PURE__*/React.createElement("div", {
    className: "jrs-prog__fill",
    style: {
      width: `${pct}%`
    }
  }), /*#__PURE__*/React.createElement("div", {
    className: "jrs-prog__thumb",
    style: {
      left: `${pct}%`
    }
  })), showTime && /*#__PURE__*/React.createElement("span", {
    className: "jrs-prog__time jrs-prog__time--end"
  }, duration ? '-' + fmt(duration - cur) : ''));
}
Object.assign(__ds_scope, { PlayProgress });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/media/PlayProgress.jsx", error: String((e && e.message) || e) }); }

// components/media/PosterCard.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
const TINTS = [['#7c5cff', '#2f1c6e'], ['#ff4d83', '#5733d4'], ['#38bdf8', '#1f2b6e'], ['#2ed47f', '#0f3a44'], ['#ffb020', '#6e2f1c'], ['#a988ff', '#4527a3']];
if (typeof document !== 'undefined' && !document.getElementById('jrs-poster-css')) {
  const s = document.createElement('style');
  s.id = 'jrs-poster-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
const Play = () => /*#__PURE__*/React.createElement("svg", {
  viewBox: "0 0 24 24",
  fill: "currentColor"
}, /*#__PURE__*/React.createElement("path", {
  d: "M8 5v14l11-7z"
}));
function hash(str = '') {
  let h = 0;
  for (let i = 0; i < str.length; i++) h = h * 31 + str.charCodeAt(i) | 0;
  return Math.abs(h);
}
function PosterCard({
  title,
  year,
  rating,
  badge,
  progress,
  src,
  wide = false,
  meta,
  onClick,
  className = '',
  ...rest
}) {
  const [a, b] = TINTS[hash(title) % TINTS.length];
  const cls = ['jrs-poster', wide ? 'jrs-poster--wide' : '', className].filter(Boolean).join(' ');
  const sub = meta || [year, rating != null ? null : null].filter(Boolean);
  return /*#__PURE__*/React.createElement("button", _extends({
    className: cls,
    onClick: onClick
  }, rest), /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__art"
  }, src ? /*#__PURE__*/React.createElement("img", {
    src: src,
    alt: title
  }) : /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__ph",
    style: {
      background: `radial-gradient(120% 90% at 75% 12%, ${a}, ${b})`
    }
  }, /*#__PURE__*/React.createElement("span", null, title)), /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__badges"
  }, /*#__PURE__*/React.createElement("span", null, badge)), /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__overlay"
  }, /*#__PURE__*/React.createElement("span", {
    className: "jrs-poster__play"
  }, /*#__PURE__*/React.createElement(Play, null))), progress != null && /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__progress"
  }, /*#__PURE__*/React.createElement("i", {
    style: {
      width: `${Math.max(0, Math.min(100, progress))}%`
    }
  }))), /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__meta"
  }, /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__title"
  }, title), /*#__PURE__*/React.createElement("div", {
    className: "jrs-poster__sub"
  }, year && /*#__PURE__*/React.createElement("span", null, year), year && rating != null && /*#__PURE__*/React.createElement("span", {
    className: "jrs-poster__dot"
  }), rating != null && /*#__PURE__*/React.createElement("span", {
    className: "jrs-poster__rate"
  }, "\u2605 ", rating), meta)));
}
Object.assign(__ds_scope, { PosterCard });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/media/PosterCard.jsx", error: String((e && e.message) || e) }); }

// components/media/RatingStars.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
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
  const s = document.createElement('style');
  s.id = 'jrs-stars-css';
  s.textContent = CSS;
  document.head.appendChild(s);
}
const Star = () => /*#__PURE__*/React.createElement("svg", {
  viewBox: "0 0 24 24",
  fill: "currentColor"
}, /*#__PURE__*/React.createElement("path", {
  d: "M12 2.5l2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 18.9 6.1 20.5l1.2-6.5L2.5 9.4l6.6-.9z"
}));
function RatingStars({
  value = 0,
  max = 5,
  outOf,
  size = 'md',
  showValue = false,
  className = '',
  ...rest
}) {
  // outOf lets you pass a 10-point score; we normalize to `max` stars.
  const norm = outOf ? value / outOf * max : value;
  const clamped = Math.max(0, Math.min(max, norm));
  const cls = ['jrs-stars', `jrs-stars--${size}`, className].filter(Boolean).join(' ');
  const stars = Array.from({
    length: max
  });
  return /*#__PURE__*/React.createElement("span", _extends({
    className: cls
  }, rest), /*#__PURE__*/React.createElement("span", {
    className: "jrs-stars__row",
    "aria-label": `${clamped.toFixed(1)} of ${max} stars`
  }, /*#__PURE__*/React.createElement("span", {
    className: "jrs-stars__base"
  }, stars.map((_, i) => /*#__PURE__*/React.createElement(Star, {
    key: i
  }))), /*#__PURE__*/React.createElement("span", {
    className: "jrs-stars__fill",
    style: {
      width: `${clamped / max * 100}%`
    }
  }, stars.map((_, i) => /*#__PURE__*/React.createElement(Star, {
    key: i
  })))), showValue && /*#__PURE__*/React.createElement("span", {
    className: "jrs-stars__num"
  }, outOf ? value.toFixed(1) : clamped.toFixed(1)));
}
Object.assign(__ds_scope, { RatingStars });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/media/RatingStars.jsx", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/DetailScreen.js
try { (() => {
/* DetailScreen — title page with backdrop, metadata, cast, related. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const {
    Button,
    IconButton,
    Badge,
    Tag,
    Avatar,
    PosterCard,
    RatingStars
  } = NS;
  const Icon = ({
    n,
    s = 18
  }) => /*#__PURE__*/React.createElement("i", {
    "data-lucide": n,
    style: {
      width: s,
      height: s
    }
  });
  const FALLBACK = 'A sweeping, beautifully shot story that rewards the big screen — restored here in pristine quality with a fully lossless soundtrack.';
  function TINT(title) {
    const T = [['#7c5cff', '#2f1c6e'], ['#ff4d83', '#5733d4'], ['#38bdf8', '#1f2b6e'], ['#2ed47f', '#0f3a44'], ['#ffb020', '#6e2f1c']];
    let h = 0;
    for (let i = 0; i < title.length; i++) h = h * 31 + title.charCodeAt(i) | 0;
    return T[Math.abs(h) % T.length];
  }
  function DetailScreen({
    item,
    data,
    onPlay,
    onOpen
  }) {
    const [a, b] = item.tint || TINT(item.title);
    const genres = item.genres || ['Drama'];
    const related = data.shows.concat(data.movies).filter(m => m.title !== item.title).slice(0, 7);
    return /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__backdrop",
      style: {
        background: `radial-gradient(120% 120% at 80% 0%, ${a}, ${b} 55%, #0a0b12 100%)`
      }
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__backdrop-scrim"
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__top"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__poster",
      style: {
        background: `radial-gradient(120% 90% at 70% 15%, ${a}, ${b})`
      }
    }, /*#__PURE__*/React.createElement("span", null, item.title)), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__info"
    }, /*#__PURE__*/React.createElement("h1", {
      className: "jrs-detail__title"
    }, item.title), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__meta"
    }, /*#__PURE__*/React.createElement("span", null, item.year), /*#__PURE__*/React.createElement("i", {
      className: "jrs-dot"
    }), /*#__PURE__*/React.createElement("span", null, item.runtime || '1h 58m'), /*#__PURE__*/React.createElement("i", {
      className: "jrs-dot"
    }), /*#__PURE__*/React.createElement("span", {
      className: "jrs-age"
    }, item.age || 'PG-13'), /*#__PURE__*/React.createElement(Badge, {
      tone: "quality"
    }, item.quality || '4K'), item.hdr && /*#__PURE__*/React.createElement(Badge, {
      tone: "hdr"
    }, "HDR10"), /*#__PURE__*/React.createElement(Badge, {
      tone: "quality"
    }, "TrueHD 7.1")), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__rating"
    }, /*#__PURE__*/React.createElement(RatingStars, {
      value: item.rating,
      outOf: 10,
      showValue: true,
      size: "md"
    }), /*#__PURE__*/React.createElement("span", {
      className: "jrs-detail__rsrc"
    }, "JellyRS community score")), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__tags"
    }, genres.map(g => /*#__PURE__*/React.createElement(Tag, {
      key: g,
      onClick: () => {}
    }, g))), /*#__PURE__*/React.createElement("p", {
      className: "jrs-detail__overview"
    }, item.overview || FALLBACK), /*#__PURE__*/React.createElement("div", {
      className: "jrs-detail__actions"
    }, /*#__PURE__*/React.createElement(Button, {
      variant: "primary",
      size: "lg",
      icon: /*#__PURE__*/React.createElement(Icon, {
        n: "play",
        s: 20
      }),
      onClick: () => onPlay(item)
    }, "Play"), /*#__PURE__*/React.createElement(Button, {
      variant: "secondary",
      size: "lg",
      icon: /*#__PURE__*/React.createElement(Icon, {
        n: "plus",
        s: 19
      })
    }, "Watchlist"), /*#__PURE__*/React.createElement(IconButton, {
      variant: "solid",
      size: "lg",
      round: true,
      label: "Mark watched"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "check",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "solid",
      size: "lg",
      round: true,
      label: "Favorite"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "heart",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "solid",
      size: "lg",
      round: true,
      label: "More"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "ellipsis",
      s: 20
    }))))), /*#__PURE__*/React.createElement("section", {
      className: "jrs-detail__section"
    }, /*#__PURE__*/React.createElement("h2", {
      className: "jrs-row__title"
    }, "Cast & Crew"), /*#__PURE__*/React.createElement("div", {
      className: "jrs-cast"
    }, data.cast.map(c => /*#__PURE__*/React.createElement("div", {
      className: "jrs-cast__item",
      key: c.name
    }, /*#__PURE__*/React.createElement(Avatar, {
      name: c.name,
      size: "lg"
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-cast__name"
    }, c.name), /*#__PURE__*/React.createElement("div", {
      className: "jrs-cast__role"
    }, c.role))))), /*#__PURE__*/React.createElement("section", {
      className: "jrs-detail__section"
    }, /*#__PURE__*/React.createElement("h2", {
      className: "jrs-row__title"
    }, "More Like This"), /*#__PURE__*/React.createElement("div", {
      className: "jrs-row__track"
    }, related.map(m => /*#__PURE__*/React.createElement(PosterCard, {
      key: m.title,
      title: m.title,
      year: String(m.year),
      rating: m.rating,
      badge: /*#__PURE__*/React.createElement(Badge, {
        tone: "quality"
      }, m.quality),
      onClick: () => onOpen(m)
    })))), /*#__PURE__*/React.createElement("div", {
      style: {
        height: 24
      }
    }));
  }
  window.JRS_DetailScreen = DetailScreen;
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/DetailScreen.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/Home.js
try { (() => {
/* Home — featured hero + media rows. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const {
    Button,
    IconButton,
    Badge,
    PosterCard
  } = NS;
  const Icon = ({
    n,
    s = 18
  }) => /*#__PURE__*/React.createElement("i", {
    "data-lucide": n,
    style: {
      width: s,
      height: s
    }
  });
  function Hero({
    item,
    onPlay,
    onOpen
  }) {
    const [a, b] = item.tint;
    return /*#__PURE__*/React.createElement("section", {
      className: "jrs-hero"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-hero__art",
      style: {
        background: `radial-gradient(120% 130% at 78% 18%, ${a}, ${b} 60%, #0a0b12 100%)`
      }
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-hero__scrim"
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-hero__body"
    }, /*#__PURE__*/React.createElement("div", {
      className: "eyebrow"
    }, "Featured tonight"), /*#__PURE__*/React.createElement("h1", {
      className: "jrs-hero__title"
    }, item.title), /*#__PURE__*/React.createElement("div", {
      className: "jrs-hero__meta"
    }, /*#__PURE__*/React.createElement(Badge, {
      tone: "rating"
    }, "\u2605 ", item.rating), /*#__PURE__*/React.createElement("span", null, item.year), /*#__PURE__*/React.createElement("i", {
      className: "jrs-dot"
    }), /*#__PURE__*/React.createElement("span", null, item.runtime), /*#__PURE__*/React.createElement("i", {
      className: "jrs-dot"
    }), /*#__PURE__*/React.createElement("span", {
      className: "jrs-age"
    }, item.age), /*#__PURE__*/React.createElement(Badge, {
      tone: "quality"
    }, item.quality), item.hdr && /*#__PURE__*/React.createElement(Badge, {
      tone: "hdr"
    }, "HDR")), /*#__PURE__*/React.createElement("p", {
      className: "jrs-hero__overview"
    }, item.overview), /*#__PURE__*/React.createElement("div", {
      className: "jrs-hero__actions"
    }, /*#__PURE__*/React.createElement(Button, {
      variant: "primary",
      size: "lg",
      icon: /*#__PURE__*/React.createElement(Icon, {
        n: "play",
        s: 20
      }),
      onClick: () => onPlay(item)
    }, "Play"), /*#__PURE__*/React.createElement(Button, {
      variant: "glass",
      size: "lg",
      icon: /*#__PURE__*/React.createElement(Icon, {
        n: "info",
        s: 19
      }),
      onClick: () => onOpen(item)
    }, "More Info"), /*#__PURE__*/React.createElement(IconButton, {
      variant: "glass",
      size: "lg",
      round: true,
      label: "Add to watchlist"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "plus",
      s: 22
    })))));
  }
  function Row({
    title,
    children
  }) {
    const ref = React.useRef(null);
    const scroll = d => ref.current && ref.current.scrollBy({
      left: d,
      behavior: 'smooth'
    });
    return /*#__PURE__*/React.createElement("section", {
      className: "jrs-row"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-row__head"
    }, /*#__PURE__*/React.createElement("h2", {
      className: "jrs-row__title"
    }, title), /*#__PURE__*/React.createElement("div", {
      className: "jrs-row__nav"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      size: "sm",
      round: true,
      label: "Scroll left",
      onClick: () => scroll(-560)
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "chevron-left"
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      size: "sm",
      round: true,
      label: "Scroll right",
      onClick: () => scroll(560)
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "chevron-right"
    })))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-row__track",
      ref: ref
    }, children));
  }
  function Home({
    data,
    onOpen,
    onPlay
  }) {
    return /*#__PURE__*/React.createElement("div", {
      className: "jrs-home"
    }, /*#__PURE__*/React.createElement(Hero, {
      item: data.featured,
      onPlay: onPlay,
      onOpen: onOpen
    }), /*#__PURE__*/React.createElement(Row, {
      title: "Continue Watching"
    }, data.continueWatching.map(m => /*#__PURE__*/React.createElement(PosterCard, {
      key: m.title,
      wide: true,
      title: m.title,
      meta: /*#__PURE__*/React.createElement("span", {
        style: {
          color: 'var(--text-muted)'
        }
      }, m.left),
      progress: m.progress,
      badge: /*#__PURE__*/React.createElement(Badge, {
        tone: "quality"
      }, m.quality),
      onClick: () => onPlay(m)
    }))), /*#__PURE__*/React.createElement(Row, {
      title: "Recently Added Movies"
    }, data.movies.map(m => /*#__PURE__*/React.createElement(PosterCard, {
      key: m.title,
      title: m.title,
      year: String(m.year),
      rating: m.rating,
      badge: m.hdr ? /*#__PURE__*/React.createElement(Badge, {
        tone: "hdr"
      }, "HDR") : /*#__PURE__*/React.createElement(Badge, {
        tone: "quality"
      }, m.quality),
      onClick: () => onOpen(m)
    }))), /*#__PURE__*/React.createElement(Row, {
      title: "Trending Shows"
    }, data.shows.map(m => /*#__PURE__*/React.createElement(PosterCard, {
      key: m.title,
      title: m.title,
      year: String(m.year),
      rating: m.rating,
      badge: /*#__PURE__*/React.createElement(Badge, {
        tone: "quality"
      }, m.quality),
      onClick: () => onOpen(m)
    }))), /*#__PURE__*/React.createElement("div", {
      style: {
        height: 24
      }
    }));
  }
  window.JRS_Home = Home;
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/Home.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/LibraryScreen.js
try { (() => {
/* LibraryScreen — filterable poster grid (also used for search results). */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const {
    Badge,
    Tag,
    PosterCard
  } = NS;
  const Icon = ({
    n,
    s = 16
  }) => /*#__PURE__*/React.createElement("i", {
    "data-lucide": n,
    style: {
      width: s,
      height: s
    }
  });
  function LibraryScreen({
    title,
    subtitle,
    items,
    genres,
    activeGenre,
    onGenre,
    onOpen
  }) {
    return /*#__PURE__*/React.createElement("div", {
      className: "jrs-library"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-library__head"
    }, /*#__PURE__*/React.createElement("div", null, /*#__PURE__*/React.createElement("div", {
      className: "eyebrow"
    }, subtitle || 'Library'), /*#__PURE__*/React.createElement("h1", {
      className: "jrs-library__title"
    }, title)), /*#__PURE__*/React.createElement("div", {
      className: "jrs-library__count"
    }, items.length, " titles")), genres && genres.length > 0 && /*#__PURE__*/React.createElement("div", {
      className: "jrs-library__filters"
    }, /*#__PURE__*/React.createElement(Tag, {
      selected: !activeGenre,
      onClick: () => onGenre(null)
    }, "All"), genres.map(g => /*#__PURE__*/React.createElement(Tag, {
      key: g,
      selected: activeGenre === g,
      onClick: () => onGenre(g)
    }, g))), items.length === 0 ? /*#__PURE__*/React.createElement("div", {
      className: "jrs-library__empty"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "search-x",
      s: 30
    }), /*#__PURE__*/React.createElement("p", null, "No titles match your search.")) : /*#__PURE__*/React.createElement("div", {
      className: "jrs-library__grid"
    }, items.map(m => /*#__PURE__*/React.createElement(PosterCard, {
      key: m.title,
      title: m.title,
      year: String(m.year),
      rating: m.rating,
      badge: m.hdr ? /*#__PURE__*/React.createElement(Badge, {
        tone: "hdr"
      }, "HDR") : /*#__PURE__*/React.createElement(Badge, {
        tone: "quality"
      }, m.quality),
      onClick: () => onOpen(m)
    }))), /*#__PURE__*/React.createElement("div", {
      style: {
        height: 24
      }
    }));
  }
  window.JRS_LibraryScreen = LibraryScreen;
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/LibraryScreen.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/PlayerScreen.js
try { (() => {
/* PlayerScreen — full-bleed video surface with glass transport controls. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const {
    IconButton,
    Badge,
    Slider,
    PlayProgress
  } = NS;
  const Icon = ({
    n,
    s = 22
  }) => /*#__PURE__*/React.createElement("i", {
    "data-lucide": n,
    style: {
      width: s,
      height: s
    }
  });
  const DURATION = 9969; // 2h 46m 09s

  function PlayerScreen({
    item,
    onClose
  }) {
    const [playing, setPlaying] = React.useState(true);
    const [pct, setPct] = React.useState(14);
    const [vol, setVol] = React.useState(72);
    const [muted, setMuted] = React.useState(false);
    const [cc, setCc] = React.useState(true);
    const [a, b] = item.tint || ['#7c5cff', '#2f1c6e'];
    React.useEffect(() => {
      if (!playing) return;
      const id = setInterval(() => setPct(p => p >= 100 ? 100 : p + 100 / DURATION), 1000);
      return () => clearInterval(id);
    }, [playing]);
    return /*#__PURE__*/React.createElement("div", {
      className: "jrs-player"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__stage",
      style: {
        background: `radial-gradient(80% 90% at 50% 38%, ${a}33, #050509 72%)`
      }
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__np"
    }, /*#__PURE__*/React.createElement("div", {
      className: "eyebrow",
      style: {
        color: 'var(--violet-300)'
      }
    }, "Now Playing"), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__nptitle"
    }, item.title))), /*#__PURE__*/React.createElement("header", {
      className: "jrs-player__top"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "glass",
      round: true,
      size: "lg",
      label: "Back",
      onClick: onClose
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "chevron-down"
    })), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__crumbs"
    }, /*#__PURE__*/React.createElement("span", null, item.title), /*#__PURE__*/React.createElement("span", {
      className: "jrs-player__sub"
    }, item.sub || `${item.year || 2024} · ${item.quality || '4K'}`)), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__topright"
    }, /*#__PURE__*/React.createElement(Badge, {
      tone: "quality"
    }, "4K \xB7 HEVC"), /*#__PURE__*/React.createElement(Badge, {
      tone: "hdr"
    }, "HDR10"))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__controls"
    }, /*#__PURE__*/React.createElement(PlayProgress, {
      value: pct,
      buffered: Math.min(100, pct + 16),
      duration: DURATION,
      interactive: true,
      showTime: true,
      onSeek: setPct
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__bar"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__cluster"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "glass",
      round: true,
      label: "Previous"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "skip-back",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "glass",
      round: true,
      label: "Back 10s"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "rotate-ccw",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "brand",
      round: true,
      size: "lg",
      label: playing ? 'Pause' : 'Play',
      onClick: () => setPlaying(p => !p)
    }, /*#__PURE__*/React.createElement(Icon, {
      n: playing ? 'pause' : 'play',
      s: 26
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "glass",
      round: true,
      label: "Forward 10s"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "rotate-cw",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "glass",
      round: true,
      label: "Next"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "skip-forward",
      s: 20
    }))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__volume"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Mute",
      onClick: () => setMuted(m => !m)
    }, /*#__PURE__*/React.createElement(Icon, {
      n: muted || vol === 0 ? 'volume-x' : 'volume-2',
      s: 20
    })), /*#__PURE__*/React.createElement("div", {
      style: {
        width: 110
      }
    }, /*#__PURE__*/React.createElement(Slider, {
      value: muted ? 0 : vol,
      onChange: v => {
        setVol(v);
        setMuted(false);
      }
    }))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-player__cluster"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      active: cc,
      label: "Subtitles",
      onClick: () => setCc(c => !c)
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "captions",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Audio & subtitles"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "languages",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Episodes"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "list-video",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Settings"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "settings",
      s: 20
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Fullscreen"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "maximize",
      s: 20
    }))))));
  }
  window.JRS_PlayerScreen = PlayerScreen;
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/PlayerScreen.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/Sidebar.js
try { (() => {
/* Sidebar — primary navigation rail. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const {
    Avatar
  } = NS;
  const Icon = ({
    n
  }) => /*#__PURE__*/React.createElement("i", {
    "data-lucide": n,
    style: {
      width: 19,
      height: 19
    }
  });
  const NAV = [{
    id: 'home',
    label: 'Home',
    icon: 'house'
  }, {
    id: 'movies',
    label: 'Movies',
    icon: 'clapperboard'
  }, {
    id: 'shows',
    label: 'TV Shows',
    icon: 'tv-minimal'
  }, {
    id: 'live',
    label: 'Live TV',
    icon: 'radio'
  }, {
    id: 'music',
    label: 'Music',
    icon: 'disc-3'
  }];
  const LIBS = [{
    id: 'films',
    label: 'Films',
    icon: 'film'
  }, {
    id: 'series',
    label: 'Series',
    icon: 'monitor-play'
  }, {
    id: 'docs',
    label: 'Documentaries',
    icon: 'compass'
  }];
  function NavItem({
    item,
    active,
    onNav
  }) {
    return /*#__PURE__*/React.createElement("button", {
      className: 'jrs-nav' + (active ? ' jrs-nav--active' : ''),
      onClick: () => onNav(item.id)
    }, /*#__PURE__*/React.createElement("span", {
      className: "jrs-nav__ico"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: item.icon
    })), /*#__PURE__*/React.createElement("span", null, item.label));
  }
  function Sidebar({
    active,
    onNav
  }) {
    return /*#__PURE__*/React.createElement("aside", {
      className: "jrs-sidebar"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__brand"
    }, /*#__PURE__*/React.createElement("img", {
      src: "../../assets/logo-mark.svg",
      alt: "",
      width: "30",
      height: "30"
    }), /*#__PURE__*/React.createElement("span", {
      className: "jrs-sidebar__word"
    }, "Jelly", /*#__PURE__*/React.createElement("b", null, "RS"))), /*#__PURE__*/React.createElement("nav", {
      className: "jrs-sidebar__nav"
    }, NAV.map(i => /*#__PURE__*/React.createElement(NavItem, {
      key: i.id,
      item: i,
      active: active === i.id,
      onNav: onNav
    }))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__heading"
    }, "Libraries"), /*#__PURE__*/React.createElement("nav", {
      className: "jrs-sidebar__nav"
    }, LIBS.map(i => /*#__PURE__*/React.createElement(NavItem, {
      key: i.id,
      item: i,
      active: active === i.id,
      onNav: onNav
    }))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__spacer"
    }), /*#__PURE__*/React.createElement("button", {
      className: "jrs-nav"
    }, /*#__PURE__*/React.createElement("span", {
      className: "jrs-nav__ico"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "settings"
    })), /*#__PURE__*/React.createElement("span", null, "Settings")), /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__profile"
    }, /*#__PURE__*/React.createElement(Avatar, {
      name: "Ava Reyes",
      size: "md"
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__who"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__name"
    }, "Ava Reyes"), /*#__PURE__*/React.createElement("div", {
      className: "jrs-sidebar__server"
    }, "media.home")), /*#__PURE__*/React.createElement("span", {
      className: "jrs-nav__ico",
      style: {
        marginLeft: 'auto'
      }
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "chevron-right"
    }))));
  }
  window.JRS_Sidebar = Sidebar;
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/Sidebar.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/TopBar.js
try { (() => {
/* TopBar — frameless window chrome: nav, search, window controls. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const {
    Input,
    IconButton
  } = NS;
  const Icon = ({
    n,
    s = 18
  }) => /*#__PURE__*/React.createElement("i", {
    "data-lucide": n,
    style: {
      width: s,
      height: s
    }
  });
  function TopBar({
    canBack,
    onBack,
    query,
    onQuery
  }) {
    return /*#__PURE__*/React.createElement("header", {
      className: "jrs-topbar"
    }, /*#__PURE__*/React.createElement("div", {
      className: "jrs-topbar__nav"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      size: "sm",
      round: true,
      label: "Back",
      onClick: onBack,
      disabled: !canBack
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "chevron-left"
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      size: "sm",
      round: true,
      label: "Forward",
      disabled: true
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "chevron-right"
    }))), /*#__PURE__*/React.createElement("div", {
      className: "jrs-topbar__search"
    }, /*#__PURE__*/React.createElement(Input, {
      pill: true,
      icon: /*#__PURE__*/React.createElement(Icon, {
        n: "search",
        s: 17
      }),
      placeholder: "Search movies, shows, people\u2026",
      value: query,
      onChange: e => onQuery(e.target.value),
      fullWidth: true
    })), /*#__PURE__*/React.createElement("div", {
      className: "jrs-topbar__tools"
    }, /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Cast"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "cast"
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Filters"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "sliders-horizontal"
    })), /*#__PURE__*/React.createElement(IconButton, {
      variant: "ghost",
      label: "Notifications"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "bell"
    })), /*#__PURE__*/React.createElement("div", {
      className: "jrs-winctl"
    }, /*#__PURE__*/React.createElement("button", {
      className: "jrs-winctl__btn",
      "aria-label": "Minimize"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "minus",
      s: 15
    })), /*#__PURE__*/React.createElement("button", {
      className: "jrs-winctl__btn",
      "aria-label": "Maximize"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "square",
      s: 12
    })), /*#__PURE__*/React.createElement("button", {
      className: "jrs-winctl__btn jrs-winctl__btn--close",
      "aria-label": "Close"
    }, /*#__PURE__*/React.createElement(Icon, {
      n: "x",
      s: 15
    })))));
  }
  window.JRS_TopBar = TopBar;
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/TopBar.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/app.js
try { (() => {
/* App shell — navigation state machine across Home / Library / Detail + Player overlay. */
(function () {
  const {
    useState,
    useEffect,
    useMemo
  } = React;
  function App() {
    const data = window.JRS_DATA;
    const allTitles = useMemo(() => [data.featured, ...data.movies, ...data.shows].filter((v, i, a) => a.findIndex(x => x.title === v.title) === i), [data]);
    const [stack, setStack] = useState([{
      name: 'home'
    }]);
    const [player, setPlayer] = useState(null);
    const [query, setQuery] = useState('');
    const [genre, setGenre] = useState(null);
    const view = stack[stack.length - 1];
    const push = v => {
      setStack(s => [...s, v]);
      setGenre(null);
    };
    const back = () => setStack(s => s.length > 1 ? s.slice(0, -1) : s);
    const nav = id => {
      setQuery('');
      setGenre(null);
      if (id === 'home') return setStack([{
        name: 'home'
      }]);
      const map = {
        movies: {
          title: 'Movies',
          items: data.movies
        },
        shows: {
          title: 'TV Shows',
          items: data.shows
        },
        films: {
          title: 'Films',
          items: data.movies
        },
        series: {
          title: 'Series',
          items: data.shows
        },
        docs: {
          title: 'Documentaries',
          items: data.movies.slice(0, 4)
        },
        live: {
          title: 'Live TV',
          items: data.shows.slice(0, 5)
        },
        music: {
          title: 'Music',
          items: data.shows.slice(2)
        }
      };
      const m = map[id] || map.movies;
      setStack([{
        name: 'library',
        id,
        ...m
      }]);
    };
    const openDetail = item => push({
      name: 'detail',
      item
    });
    const play = item => setPlayer(item);

    // search overrides current content
    const searching = query.trim().length > 0;
    const searchResults = allTitles.filter(m => m.title.toLowerCase().includes(query.trim().toLowerCase()));
    const activeNav = view.name === 'home' ? 'home' : view.name === 'library' ? view.id : '';

    // refresh Lucide icons after each render
    useEffect(() => {
      if (window.lucide) window.lucide.createIcons();
    });
    let content;
    if (searching) {
      content = /*#__PURE__*/React.createElement(window.JRS_LibraryScreen, {
        title: `Results for “${query.trim()}”`,
        subtitle: "Search",
        items: searchResults,
        onOpen: openDetail
      });
    } else if (view.name === 'home') {
      content = /*#__PURE__*/React.createElement(window.JRS_Home, {
        data: data,
        onOpen: openDetail,
        onPlay: play
      });
    } else if (view.name === 'library') {
      const genres = [...new Set(view.items.flatMap(m => m.genres || []))];
      const items = genre ? view.items.filter(m => (m.genres || []).includes(genre)) : view.items;
      content = /*#__PURE__*/React.createElement(window.JRS_LibraryScreen, {
        title: view.title,
        subtitle: "Library",
        items: items,
        genres: genres,
        activeGenre: genre,
        onGenre: setGenre,
        onOpen: openDetail
      });
    } else if (view.name === 'detail') {
      content = /*#__PURE__*/React.createElement(window.JRS_DetailScreen, {
        item: view.item,
        data: data,
        onPlay: play,
        onOpen: openDetail
      });
    }
    return /*#__PURE__*/React.createElement("div", {
      className: "jrs-app"
    }, /*#__PURE__*/React.createElement(window.JRS_Sidebar, {
      active: activeNav,
      onNav: nav
    }), /*#__PURE__*/React.createElement("main", {
      className: "jrs-main"
    }, /*#__PURE__*/React.createElement(window.JRS_TopBar, {
      canBack: stack.length > 1,
      onBack: back,
      query: query,
      onQuery: setQuery
    }), /*#__PURE__*/React.createElement("div", {
      className: "jrs-scroll",
      key: stack.length + (searching ? 's' : '') + view.name
    }, content)), player && /*#__PURE__*/React.createElement(window.JRS_PlayerScreen, {
      item: player,
      onClose: () => setPlayer(null)
    }));
  }
  ReactDOM.createRoot(document.getElementById('root')).render(/*#__PURE__*/React.createElement(App, null));
})();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/app.js", error: String((e && e.message) || e) }); }

// ui_kits/jellyrs-desktop/data.js
try { (() => {
/* JellyRS Desktop — mock library data (fictional sample content). */
window.JRS_DATA = function () {
  const featured = {
    id: 'dune2',
    title: 'Dune: Part Two',
    year: 2024,
    runtime: '2h 46m',
    rating: 8.7,
    age: 'PG-13',
    quality: '4K',
    hdr: true,
    genres: ['Sci-Fi', 'Adventure', 'Drama'],
    overview: 'Paul Atreides unites with the Fremen to wage war against House Harkonnen, torn between the love of his life and the fate of the known universe.',
    tint: ['#7c5cff', '#2f1c6e']
  };
  const movies = [{
    title: 'Poor Things',
    year: 2023,
    rating: 8.0,
    quality: '4K',
    hdr: true,
    genres: ['Comedy', 'Romance']
  }, {
    title: 'Oppenheimer',
    year: 2023,
    rating: 8.3,
    quality: '4K',
    hdr: true,
    genres: ['Drama', 'History']
  }, {
    title: 'The Holdovers',
    year: 2023,
    rating: 7.9,
    quality: '1080p',
    genres: ['Comedy', 'Drama']
  }, {
    title: 'Past Lives',
    year: 2023,
    rating: 7.8,
    quality: '4K',
    genres: ['Romance', 'Drama']
  }, {
    title: 'Anatomy of a Fall',
    year: 2023,
    rating: 7.7,
    quality: '1080p',
    genres: ['Thriller']
  }, {
    title: 'Killers of the Flower Moon',
    year: 2023,
    rating: 7.6,
    quality: '4K',
    hdr: true,
    genres: ['Crime']
  }, {
    title: 'The Zone of Interest',
    year: 2023,
    rating: 7.4,
    quality: '1080p',
    genres: ['Drama', 'War']
  }];
  const continueWatching = [{
    title: 'The Bear',
    sub: 'S3 · E4 · The Tower',
    progress: 62,
    quality: '4K',
    wide: true,
    left: '18 min left'
  }, {
    title: 'Shōgun',
    sub: 'S1 · E7 · A Stick of Time',
    progress: 34,
    quality: '4K',
    hdr: true,
    wide: true,
    left: '41 min left'
  }, {
    title: 'Fallout',
    sub: 'S1 · E2 · The Target',
    progress: 81,
    quality: '4K',
    wide: true,
    left: '9 min left'
  }, {
    title: 'Ripley',
    sub: 'S1 · E5 · VI Lucio',
    progress: 12,
    quality: '1080p',
    wide: true,
    left: '52 min left'
  }];
  const shows = [{
    title: 'Severance',
    year: 2022,
    rating: 8.7,
    quality: '4K',
    hdr: true,
    genres: ['Sci-Fi', 'Thriller']
  }, {
    title: 'The Last of Us',
    year: 2023,
    rating: 8.7,
    quality: '4K',
    hdr: true,
    genres: ['Drama', 'Horror']
  }, {
    title: 'Andor',
    year: 2022,
    rating: 8.4,
    quality: '4K',
    genres: ['Sci-Fi']
  }, {
    title: 'Slow Horses',
    year: 2022,
    rating: 8.2,
    quality: '4K',
    genres: ['Thriller']
  }, {
    title: 'Blue Eye Samurai',
    year: 2023,
    rating: 8.6,
    quality: '4K',
    hdr: true,
    genres: ['Animation']
  }, {
    title: 'Dark',
    year: 2017,
    rating: 8.7,
    quality: '1080p',
    genres: ['Sci-Fi', 'Mystery']
  }, {
    title: 'Arcane',
    year: 2021,
    rating: 9.0,
    quality: '4K',
    hdr: true,
    genres: ['Animation']
  }];
  const cast = [{
    name: 'Timothée Chalamet',
    role: 'Paul Atreides'
  }, {
    name: 'Zendaya',
    role: 'Chani'
  }, {
    name: 'Rebecca Ferguson',
    role: 'Lady Jessica'
  }, {
    name: 'Javier Bardem',
    role: 'Stilgar'
  }, {
    name: 'Austin Butler',
    role: 'Feyd-Rautha'
  }, {
    name: 'Florence Pugh',
    role: 'Princess Irulan'
  }];
  return {
    featured,
    movies,
    continueWatching,
    shows,
    cast
  };
}();
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/jellyrs-desktop/data.js", error: String((e && e.message) || e) }); }

__ds_ns.Avatar = __ds_scope.Avatar;

__ds_ns.Badge = __ds_scope.Badge;

__ds_ns.Button = __ds_scope.Button;

__ds_ns.IconButton = __ds_scope.IconButton;

__ds_ns.Spinner = __ds_scope.Spinner;

__ds_ns.Tag = __ds_scope.Tag;

__ds_ns.Input = __ds_scope.Input;

__ds_ns.Slider = __ds_scope.Slider;

__ds_ns.Switch = __ds_scope.Switch;

__ds_ns.PlayProgress = __ds_scope.PlayProgress;

__ds_ns.PosterCard = __ds_scope.PosterCard;

__ds_ns.RatingStars = __ds_scope.RatingStars;

})();
