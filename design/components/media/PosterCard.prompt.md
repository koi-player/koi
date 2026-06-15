The fundamental library tile. Compose these inside a horizontally-scrolling row.

```jsx
<PosterCard title="Dune: Part Two" year="2024" rating={8.7}
  badge={<Badge tone="quality">4K</Badge>} onClick={open} />
<PosterCard title="The Bear" wide progress={62} year="S3 · E4" />
```

Pass `src` for real artwork; without it a deterministic gradient placeholder is drawn from the title. Use `wide` for episode/continue-watching rows, `progress` for resume state.
