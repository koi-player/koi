Draggable slider for volume, brightness, and numeric settings. Gradient fill, springy thumb that blooms on grab.

```jsx
<Slider label="Volume" defaultValue={70} showValue format={v => v + '%'} onChange={setVol} />
```

For video seek bars use the dedicated `PlayProgress` component instead.
