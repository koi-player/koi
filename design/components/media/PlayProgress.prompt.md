Video timeline. Use `interactive` + `showTime` + `duration` for the player scrubber; plain `slim` for a static resume indicator.

```jsx
<PlayProgress value={38} buffered={55} duration={9969} interactive showTime onSeek={seek} />
<PlayProgress value={62} slim />
```
