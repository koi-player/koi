import * as React from 'react';

/** Video seek / progress bar with buffered track, scrubber thumb, and optional time labels. */
export interface PlayProgressProps extends React.HTMLAttributes<HTMLDivElement> {
  /** Played percentage 0–100. */
  value?: number;
  /** Buffered percentage 0–100 — drawn as a lighter fill. */
  buffered?: number;
  /** Total duration in seconds — enables time labels. */
  duration?: number;
  /** Allow scrubbing (drag/click to seek). @default false */
  interactive?: boolean;
  /** Thinner track (continue-watching cards). @default false */
  slim?: boolean;
  /** Show current / remaining time on either side. @default false */
  showTime?: boolean;
  /** Fired with the new percentage while scrubbing. */
  onSeek?: (pct: number) => void;
}

export function PlayProgress(props: PlayProgressProps): JSX.Element;
