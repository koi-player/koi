import * as React from 'react';

/** Indeterminate loading spinner in the brand violet. */
export interface SpinnerProps extends React.HTMLAttributes<HTMLSpanElement> {
  /** Diameter in px. @default 24 */
  size?: number;
  /** Stroke width in px. @default 3 */
  stroke?: number;
}

export function Spinner(props: SpinnerProps): JSX.Element;
