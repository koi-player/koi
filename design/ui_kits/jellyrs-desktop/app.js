/* App shell — navigation state machine across Home / Library / Detail + Player overlay. */
(function () {
  const { useState, useEffect, useMemo } = React;

  function App() {
    const data = window.JRS_DATA;
    const allTitles = useMemo(
      () => [data.featured, ...data.movies, ...data.shows].filter((v, i, a) => a.findIndex((x) => x.title === v.title) === i),
      [data]
    );

    const [stack, setStack] = useState([{ name: 'home' }]);
    const [player, setPlayer] = useState(null);
    const [query, setQuery] = useState('');
    const [genre, setGenre] = useState(null);

    const view = stack[stack.length - 1];
    const push = (v) => { setStack((s) => [...s, v]); setGenre(null); };
    const back = () => setStack((s) => (s.length > 1 ? s.slice(0, -1) : s));
    const nav = (id) => {
      setQuery('');
      setGenre(null);
      if (id === 'home') return setStack([{ name: 'home' }]);
      const map = {
        movies: { title: 'Movies', items: data.movies },
        shows: { title: 'TV Shows', items: data.shows },
        films: { title: 'Films', items: data.movies },
        series: { title: 'Series', items: data.shows },
        docs: { title: 'Documentaries', items: data.movies.slice(0, 4) },
        live: { title: 'Live TV', items: data.shows.slice(0, 5) },
        music: { title: 'Music', items: data.shows.slice(2) },
      };
      const m = map[id] || map.movies;
      setStack([{ name: 'library', id, ...m }]);
    };
    const openDetail = (item) => push({ name: 'detail', item });
    const play = (item) => setPlayer(item);

    // search overrides current content
    const searching = query.trim().length > 0;
    const searchResults = allTitles.filter((m) => m.title.toLowerCase().includes(query.trim().toLowerCase()));

    const activeNav = view.name === 'home' ? 'home' : view.name === 'library' ? view.id : '';

    // refresh Lucide icons after each render
    useEffect(() => { if (window.lucide) window.lucide.createIcons(); });

    let content;
    if (searching) {
      content = <window.JRS_LibraryScreen title={`Results for “${query.trim()}”`} subtitle="Search"
        items={searchResults} onOpen={openDetail} />;
    } else if (view.name === 'home') {
      content = <window.JRS_Home data={data} onOpen={openDetail} onPlay={play} />;
    } else if (view.name === 'library') {
      const genres = [...new Set(view.items.flatMap((m) => m.genres || []))];
      const items = genre ? view.items.filter((m) => (m.genres || []).includes(genre)) : view.items;
      content = <window.JRS_LibraryScreen title={view.title} subtitle="Library" items={items}
        genres={genres} activeGenre={genre} onGenre={setGenre} onOpen={openDetail} />;
    } else if (view.name === 'detail') {
      content = <window.JRS_DetailScreen item={view.item} data={data} onPlay={play} onOpen={openDetail} />;
    }

    return (
      <div className="jrs-app">
        <window.JRS_Sidebar active={activeNav} onNav={nav} />
        <main className="jrs-main">
          <window.JRS_TopBar canBack={stack.length > 1} onBack={back} query={query} onQuery={setQuery} />
          <div className="jrs-scroll" key={stack.length + (searching ? 's' : '') + view.name}>{content}</div>
        </main>
        {player && <window.JRS_PlayerScreen item={player} onClose={() => setPlayer(null)} />}
      </div>
    );
  }

  ReactDOM.createRoot(document.getElementById('root')).render(<App />);
})();
