Icon-only button — the workhorse of player chrome, toolbars, and card overlays. Always pass `label` for accessibility.

```jsx
<IconButton variant="glass" round size="lg" label="Play"><PlayIcon /></IconButton>
<IconButton label="Mute" active><VolumeIcon /></IconButton>
```

`variant="glass"` for controls floating over video/poster art; `brand` for the primary circular play button; `ghost` in toolbars. Use `active` for toggled states (shuffle, subtitles on).
