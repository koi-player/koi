Primary action trigger for JellyRS — use for the dominant action on any surface (Play, Save, Add).

```jsx
<Button variant="primary" size="lg" icon={<PlayIcon />}>Play</Button>
<Button variant="secondary">Add to Watchlist</Button>
<Button variant="ghost" size="sm">Cancel</Button>
```

Variants: `primary` (gradient + glow — one per view), `secondary` (solid surface), `ghost` (text only), `glass` (translucent — use over poster/backdrop art), `danger`. Sizes `sm | md | lg`. Pass `loading` for async actions, `icon`/`iconRight` for affordances, `fullWidth` in narrow panels.
