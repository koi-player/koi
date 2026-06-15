/* Sidebar — primary navigation rail. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const { Avatar } = NS;
  const Icon = ({ n }) => <i data-lucide={n} style={{ width: 19, height: 19 }} />;

  const NAV = [
    { id: 'home', label: 'Home', icon: 'house' },
    { id: 'movies', label: 'Movies', icon: 'clapperboard' },
    { id: 'shows', label: 'TV Shows', icon: 'tv-minimal' },
    { id: 'live', label: 'Live TV', icon: 'radio' },
    { id: 'music', label: 'Music', icon: 'disc-3' },
  ];
  const LIBS = [
    { id: 'films', label: 'Films', icon: 'film' },
    { id: 'series', label: 'Series', icon: 'monitor-play' },
    { id: 'docs', label: 'Documentaries', icon: 'compass' },
  ];

  function NavItem({ item, active, onNav }) {
    return (
      <button className={'jrs-nav' + (active ? ' jrs-nav--active' : '')} onClick={() => onNav(item.id)}>
        <span className="jrs-nav__ico"><Icon n={item.icon} /></span>
        <span>{item.label}</span>
      </button>
    );
  }

  function Sidebar({ active, onNav }) {
    return (
      <aside className="jrs-sidebar">
        <div className="jrs-sidebar__brand">
          <img src="../../assets/logo-mark.svg" alt="" width="30" height="30" />
          <span className="jrs-sidebar__word">Jelly<b>RS</b></span>
        </div>

        <nav className="jrs-sidebar__nav">
          {NAV.map((i) => <NavItem key={i.id} item={i} active={active === i.id} onNav={onNav} />)}
        </nav>

        <div className="jrs-sidebar__heading">Libraries</div>
        <nav className="jrs-sidebar__nav">
          {LIBS.map((i) => <NavItem key={i.id} item={i} active={active === i.id} onNav={onNav} />)}
        </nav>

        <div className="jrs-sidebar__spacer" />

        <button className="jrs-nav"><span className="jrs-nav__ico"><Icon n="settings" /></span><span>Settings</span></button>
        <div className="jrs-sidebar__profile">
          <Avatar name="Ava Reyes" size="md" />
          <div className="jrs-sidebar__who">
            <div className="jrs-sidebar__name">Ava Reyes</div>
            <div className="jrs-sidebar__server">media.home</div>
          </div>
          <span className="jrs-nav__ico" style={{ marginLeft: 'auto' }}><Icon n="chevron-right" /></span>
        </div>
      </aside>
    );
  }

  window.JRS_Sidebar = Sidebar;
})();
