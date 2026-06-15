/* Home — featured hero + media rows. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const { Button, IconButton, Badge, PosterCard } = NS;
  const Icon = ({ n, s = 18 }) => <i data-lucide={n} style={{ width: s, height: s }} />;

  function Hero({ item, onPlay, onOpen }) {
    const [a, b] = item.tint;
    return (
      <section className="jrs-hero">
        <div className="jrs-hero__art" style={{ background: `radial-gradient(120% 130% at 78% 18%, ${a}, ${b} 60%, #0a0b12 100%)` }} />
        <div className="jrs-hero__scrim" />
        <div className="jrs-hero__body">
          <div className="eyebrow">Featured tonight</div>
          <h1 className="jrs-hero__title">{item.title}</h1>
          <div className="jrs-hero__meta">
            <Badge tone="rating">★ {item.rating}</Badge>
            <span>{item.year}</span><i className="jrs-dot" />
            <span>{item.runtime}</span><i className="jrs-dot" />
            <span className="jrs-age">{item.age}</span>
            <Badge tone="quality">{item.quality}</Badge>
            {item.hdr && <Badge tone="hdr">HDR</Badge>}
          </div>
          <p className="jrs-hero__overview">{item.overview}</p>
          <div className="jrs-hero__actions">
            <Button variant="primary" size="lg" icon={<Icon n="play" s={20} />} onClick={() => onPlay(item)}>Play</Button>
            <Button variant="glass" size="lg" icon={<Icon n="info" s={19} />} onClick={() => onOpen(item)}>More Info</Button>
            <IconButton variant="glass" size="lg" round label="Add to watchlist"><Icon n="plus" s={22} /></IconButton>
          </div>
        </div>
      </section>
    );
  }

  function Row({ title, children }) {
    const ref = React.useRef(null);
    const scroll = (d) => ref.current && ref.current.scrollBy({ left: d, behavior: 'smooth' });
    return (
      <section className="jrs-row">
        <div className="jrs-row__head">
          <h2 className="jrs-row__title">{title}</h2>
          <div className="jrs-row__nav">
            <IconButton variant="ghost" size="sm" round label="Scroll left" onClick={() => scroll(-560)}><Icon n="chevron-left" /></IconButton>
            <IconButton variant="ghost" size="sm" round label="Scroll right" onClick={() => scroll(560)}><Icon n="chevron-right" /></IconButton>
          </div>
        </div>
        <div className="jrs-row__track" ref={ref}>{children}</div>
      </section>
    );
  }

  function Home({ data, onOpen, onPlay }) {
    return (
      <div className="jrs-home">
        <Hero item={data.featured} onPlay={onPlay} onOpen={onOpen} />

        <Row title="Continue Watching">
          {data.continueWatching.map((m) => (
            <PosterCard key={m.title} wide title={m.title} meta={<span style={{ color: 'var(--text-muted)' }}>{m.left}</span>}
              progress={m.progress} badge={<Badge tone="quality">{m.quality}</Badge>} onClick={() => onPlay(m)} />
          ))}
        </Row>

        <Row title="Recently Added Movies">
          {data.movies.map((m) => (
            <PosterCard key={m.title} title={m.title} year={String(m.year)} rating={m.rating}
              badge={m.hdr ? <Badge tone="hdr">HDR</Badge> : <Badge tone="quality">{m.quality}</Badge>} onClick={() => onOpen(m)} />
          ))}
        </Row>

        <Row title="Trending Shows">
          {data.shows.map((m) => (
            <PosterCard key={m.title} title={m.title} year={String(m.year)} rating={m.rating}
              badge={<Badge tone="quality">{m.quality}</Badge>} onClick={() => onOpen(m)} />
          ))}
        </Row>
        <div style={{ height: 24 }} />
      </div>
    );
  }

  window.JRS_Home = Home;
})();
