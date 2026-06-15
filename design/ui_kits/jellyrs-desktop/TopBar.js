/* TopBar — frameless window chrome: nav, search, window controls. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const { Input, IconButton } = NS;
  const Icon = ({ n, s = 18 }) => <i data-lucide={n} style={{ width: s, height: s }} />;

  function TopBar({ canBack, onBack, query, onQuery }) {
    return (
      <header className="jrs-topbar">
        <div className="jrs-topbar__nav">
          <IconButton variant="ghost" size="sm" round label="Back" onClick={onBack} disabled={!canBack}><Icon n="chevron-left" /></IconButton>
          <IconButton variant="ghost" size="sm" round label="Forward" disabled><Icon n="chevron-right" /></IconButton>
        </div>

        <div className="jrs-topbar__search">
          <Input pill icon={<Icon n="search" s={17} />} placeholder="Search movies, shows, people…"
            value={query} onChange={(e) => onQuery(e.target.value)} fullWidth />
        </div>

        <div className="jrs-topbar__tools">
          <IconButton variant="ghost" label="Cast"><Icon n="cast" /></IconButton>
          <IconButton variant="ghost" label="Filters"><Icon n="sliders-horizontal" /></IconButton>
          <IconButton variant="ghost" label="Notifications"><Icon n="bell" /></IconButton>
          <div className="jrs-winctl">
            <button className="jrs-winctl__btn" aria-label="Minimize"><Icon n="minus" s={15} /></button>
            <button className="jrs-winctl__btn" aria-label="Maximize"><Icon n="square" s={12} /></button>
            <button className="jrs-winctl__btn jrs-winctl__btn--close" aria-label="Close"><Icon n="x" s={15} /></button>
          </div>
        </div>
      </header>
    );
  }

  window.JRS_TopBar = TopBar;
})();
