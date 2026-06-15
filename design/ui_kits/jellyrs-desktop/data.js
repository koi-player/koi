/* JellyRS Desktop — mock library data (fictional sample content). */
window.JRS_DATA = (function () {
  const featured = {
    id: 'dune2', title: 'Dune: Part Two', year: 2024, runtime: '2h 46m',
    rating: 8.7, age: 'PG-13', quality: '4K', hdr: true,
    genres: ['Sci-Fi', 'Adventure', 'Drama'],
    overview: 'Paul Atreides unites with the Fremen to wage war against House Harkonnen, torn between the love of his life and the fate of the known universe.',
    tint: ['#7c5cff', '#2f1c6e'],
  };

  const movies = [
    { title: 'Poor Things', year: 2023, rating: 8.0, quality: '4K', hdr: true, genres: ['Comedy', 'Romance'] },
    { title: 'Oppenheimer', year: 2023, rating: 8.3, quality: '4K', hdr: true, genres: ['Drama', 'History'] },
    { title: 'The Holdovers', year: 2023, rating: 7.9, quality: '1080p', genres: ['Comedy', 'Drama'] },
    { title: 'Past Lives', year: 2023, rating: 7.8, quality: '4K', genres: ['Romance', 'Drama'] },
    { title: 'Anatomy of a Fall', year: 2023, rating: 7.7, quality: '1080p', genres: ['Thriller'] },
    { title: 'Killers of the Flower Moon', year: 2023, rating: 7.6, quality: '4K', hdr: true, genres: ['Crime'] },
    { title: 'The Zone of Interest', year: 2023, rating: 7.4, quality: '1080p', genres: ['Drama', 'War'] },
  ];

  const continueWatching = [
    { title: 'The Bear', sub: 'S3 · E4 · The Tower', progress: 62, quality: '4K', wide: true, left: '18 min left' },
    { title: 'Shōgun', sub: 'S1 · E7 · A Stick of Time', progress: 34, quality: '4K', hdr: true, wide: true, left: '41 min left' },
    { title: 'Fallout', sub: 'S1 · E2 · The Target', progress: 81, quality: '4K', wide: true, left: '9 min left' },
    { title: 'Ripley', sub: 'S1 · E5 · VI Lucio', progress: 12, quality: '1080p', wide: true, left: '52 min left' },
  ];

  const shows = [
    { title: 'Severance', year: 2022, rating: 8.7, quality: '4K', hdr: true, genres: ['Sci-Fi', 'Thriller'] },
    { title: 'The Last of Us', year: 2023, rating: 8.7, quality: '4K', hdr: true, genres: ['Drama', 'Horror'] },
    { title: 'Andor', year: 2022, rating: 8.4, quality: '4K', genres: ['Sci-Fi'] },
    { title: 'Slow Horses', year: 2022, rating: 8.2, quality: '4K', genres: ['Thriller'] },
    { title: 'Blue Eye Samurai', year: 2023, rating: 8.6, quality: '4K', hdr: true, genres: ['Animation'] },
    { title: 'Dark', year: 2017, rating: 8.7, quality: '1080p', genres: ['Sci-Fi', 'Mystery'] },
    { title: 'Arcane', year: 2021, rating: 9.0, quality: '4K', hdr: true, genres: ['Animation'] },
  ];

  const cast = [
    { name: 'Timothée Chalamet', role: 'Paul Atreides' },
    { name: 'Zendaya', role: 'Chani' },
    { name: 'Rebecca Ferguson', role: 'Lady Jessica' },
    { name: 'Javier Bardem', role: 'Stilgar' },
    { name: 'Austin Butler', role: 'Feyd-Rautha' },
    { name: 'Florence Pugh', role: 'Princess Irulan' },
  ];

  return { featured, movies, continueWatching, shows, cast };
})();
