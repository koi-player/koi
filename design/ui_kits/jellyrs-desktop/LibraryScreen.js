/* LibraryScreen — filterable poster grid (also used for search results). */
(function () {
  const NS = window.JellyRSDesignSystem_4503c1;
  const { Badge, Tag, PosterCard } = NS;
  const Icon = ({ n, s = 16 }) => <i data-lucide={n} style={{ width: s, height: s }} />;

  function LibraryScreen({ title, subtitle, items, genres, activeGenre, onGenre, onOpen }) {
    return (
      <div className="jrs-library">
        <div className="jrs-library__head">
          <div>
            <div className="eyebrow">{subtitle || 'Library'}</div>
            <h1 className="jrs-library__title">{title}</h1>
          </div>
          <div className="jrs-library__count">{items.length} titles</div>
        </div>
        {genres && genres.length > 0 && (
          <div className="jrs-library__filters">
            <Tag selected={!activeGenre} onClick={() => onGenre(null)}>All</Tag>
            {genres.map((g) => <Tag key={g} selected={activeGenre === g} onClick={() => onGenre(g)}>{g}</Tag>)}
          </div>
        )}
        {items.length === 0 ? (
          <div className="jrs-library__empty">
            <Icon n="search-x" s={30} />
            <p>No titles match your search.</p>
          </div>
        ) : (
          <div className="jrs-library__grid">
            {items.map((m) => (
              <PosterCard key={m.title} title={m.title} year={String(m.year)} rating={m.rating}
                badge={m.hdr ? <Badge tone="hdr">HDR</Badge> : <Badge tone="quality">{m.quality}</Badge>}
                onClick={() => onOpen(m)} />
            ))}
          </div>
        )}
        <div style={{ height: 24 }} />
      </div>
    );
  }

  window.JRS_LibraryScreen = LibraryScreen;
})();
