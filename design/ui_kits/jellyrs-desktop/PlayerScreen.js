/* PlayerScreen — full-bleed video surface with glass transport controls. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const { IconButton, Badge, Slider, PlayProgress } = NS;
  const Icon = ({ n, s = 22 }) => <i data-lucide={n} style={{ width: s, height: s }} />;
  const DURATION = 9969; // 2h 46m 09s

  function PlayerScreen({ item, onClose }) {
    const [playing, setPlaying] = React.useState(true);
    const [pct, setPct] = React.useState(14);
    const [vol, setVol] = React.useState(72);
    const [muted, setMuted] = React.useState(false);
    const [cc, setCc] = React.useState(true);
    const [a, b] = item.tint || ['#7c5cff', '#2f1c6e'];

    React.useEffect(() => {
      if (!playing) return;
      const id = setInterval(() => setPct((p) => (p >= 100 ? 100 : p + 100 / DURATION)), 1000);
      return () => clearInterval(id);
    }, [playing]);

    return (
      <div className="jrs-player">
        <div className="jrs-player__stage" style={{ background: `radial-gradient(80% 90% at 50% 38%, ${a}33, #050509 72%)` }}>
          <div className="jrs-player__np">
            <div className="eyebrow" style={{ color: 'var(--violet-300)' }}>Now Playing</div>
            <div className="jrs-player__nptitle">{item.title}</div>
          </div>
        </div>

        <header className="jrs-player__top">
          <IconButton variant="glass" round size="lg" label="Back" onClick={onClose}><Icon n="chevron-down" /></IconButton>
          <div className="jrs-player__crumbs">
            <span>{item.title}</span>
            <span className="jrs-player__sub">{item.sub || `${item.year || 2024} · ${item.quality || '4K'}`}</span>
          </div>
          <div className="jrs-player__topright">
            <Badge tone="quality">4K · HEVC</Badge>
            <Badge tone="hdr">HDR10</Badge>
          </div>
        </header>

        <div className="jrs-player__controls">
          <PlayProgress value={pct} buffered={Math.min(100, pct + 16)} duration={DURATION} interactive showTime onSeek={setPct} />
          <div className="jrs-player__bar">
            <div className="jrs-player__cluster">
              <IconButton variant="glass" round label="Previous"><Icon n="skip-back" s={20} /></IconButton>
              <IconButton variant="glass" round label="Back 10s"><Icon n="rotate-ccw" s={20} /></IconButton>
              <IconButton variant="brand" round size="lg" label={playing ? 'Pause' : 'Play'} onClick={() => setPlaying((p) => !p)}>
                <Icon n={playing ? 'pause' : 'play'} s={26} />
              </IconButton>
              <IconButton variant="glass" round label="Forward 10s"><Icon n="rotate-cw" s={20} /></IconButton>
              <IconButton variant="glass" round label="Next"><Icon n="skip-forward" s={20} /></IconButton>
            </div>

            <div className="jrs-player__volume">
              <IconButton variant="ghost" label="Mute" onClick={() => setMuted((m) => !m)}>
                <Icon n={muted || vol === 0 ? 'volume-x' : 'volume-2'} s={20} />
              </IconButton>
              <div style={{ width: 110 }}>
                <Slider value={muted ? 0 : vol} onChange={(v) => { setVol(v); setMuted(false); }} />
              </div>
            </div>

            <div className="jrs-player__cluster">
              <IconButton variant="ghost" active={cc} label="Subtitles" onClick={() => setCc((c) => !c)}><Icon n="captions" s={20} /></IconButton>
              <IconButton variant="ghost" label="Audio &amp; subtitles"><Icon n="languages" s={20} /></IconButton>
              <IconButton variant="ghost" label="Episodes"><Icon n="list-video" s={20} /></IconButton>
              <IconButton variant="ghost" label="Settings"><Icon n="settings" s={20} /></IconButton>
              <IconButton variant="ghost" label="Fullscreen"><Icon n="maximize" s={20} /></IconButton>
            </div>
          </div>
        </div>
      </div>
    );
  }

  window.JRS_PlayerScreen = PlayerScreen;
})();
