/* DetailScreen — title page with backdrop, metadata, cast, related. */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const { Button, IconButton, Badge, Tag, Avatar, PosterCard, RatingStars } = NS;
  const Icon = ({ n, s = 18 }) => <i data-lucide={n} style={{ width: s, height: s }} />;

  const FALLBACK = 'A sweeping, beautifully shot story that rewards the big screen — restored here in pristine quality with a fully lossless soundtrack.';

  function TINT(title) {
    const T = [['#7c5cff', '#2f1c6e'], ['#ff4d83', '#5733d4'], ['#38bdf8', '#1f2b6e'], ['#2ed47f', '#0f3a44'], ['#ffb020', '#6e2f1c']];
    let h = 0; for (let i = 0; i < title.length; i++) h = (h * 31 + title.charCodeAt(i)) | 0;
    return T[Math.abs(h) % T.length];
  }

  function DetailScreen({ item, data, onPlay, onOpen }) {
    const [a, b] = item.tint || TINT(item.title);
    const genres = item.genres || ['Drama'];
    const related = data.shows.concat(data.movies).filter((m) => m.title !== item.title).slice(0, 7);
    return (
      <div className="jrs-detail">
        <div className="jrs-detail__backdrop" style={{ background: `radial-gradient(120% 120% at 80% 0%, ${a}, ${b} 55%, #0a0b12 100%)` }} />
        <div className="jrs-detail__backdrop-scrim" />

        <div className="jrs-detail__top">
          <div className="jrs-detail__poster" style={{ background: `radial-gradient(120% 90% at 70% 15%, ${a}, ${b})` }}>
            <span>{item.title}</span>
          </div>
          <div className="jrs-detail__info">
            <h1 className="jrs-detail__title">{item.title}</h1>
            <div className="jrs-detail__meta">
              <span>{item.year}</span><i className="jrs-dot" />
              <span>{item.runtime || '1h 58m'}</span><i className="jrs-dot" />
              <span className="jrs-age">{item.age || 'PG-13'}</span>
              <Badge tone="quality">{item.quality || '4K'}</Badge>
              {item.hdr && <Badge tone="hdr">HDR10</Badge>}
              <Badge tone="quality">TrueHD 7.1</Badge>
            </div>
            <div className="jrs-detail__rating">
              <RatingStars value={item.rating} outOf={10} showValue size="md" />
              <span className="jrs-detail__rsrc">JellyRS community score</span>
            </div>
            <div className="jrs-detail__tags">
              {genres.map((g) => <Tag key={g} onClick={() => {}}>{g}</Tag>)}
            </div>
            <p className="jrs-detail__overview">{item.overview || FALLBACK}</p>
            <div className="jrs-detail__actions">
              <Button variant="primary" size="lg" icon={<Icon n="play" s={20} />} onClick={() => onPlay(item)}>Play</Button>
              <Button variant="secondary" size="lg" icon={<Icon n="plus" s={19} />}>Watchlist</Button>
              <IconButton variant="solid" size="lg" round label="Mark watched"><Icon n="check" s={20} /></IconButton>
              <IconButton variant="solid" size="lg" round label="Favorite"><Icon n="heart" s={20} /></IconButton>
              <IconButton variant="solid" size="lg" round label="More"><Icon n="ellipsis" s={20} /></IconButton>
            </div>
          </div>
        </div>

        <section className="jrs-detail__section">
          <h2 className="jrs-row__title">Cast &amp; Crew</h2>
          <div className="jrs-cast">
            {data.cast.map((c) => (
              <div className="jrs-cast__item" key={c.name}>
                <Avatar name={c.name} size="lg" />
                <div className="jrs-cast__name">{c.name}</div>
                <div className="jrs-cast__role">{c.role}</div>
              </div>
            ))}
          </div>
        </section>

        <section className="jrs-detail__section">
          <h2 className="jrs-row__title">More Like This</h2>
          <div className="jrs-row__track">
            {related.map((m) => (
              <PosterCard key={m.title} title={m.title} year={String(m.year)} rating={m.rating}
                badge={<Badge tone="quality">{m.quality}</Badge>} onClick={() => onOpen(m)} />
            ))}
          </div>
        </section>
        <div style={{ height: 24 }} />
      </div>
    );
  }

  window.JRS_DetailScreen = DetailScreen;
})();
