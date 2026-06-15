import * as React from 'react';

/** Gold star rating with fractional fill. Accepts a 5-point value or a 10-point score via `outOf`. */
export interface RatingStarsProps extends React.HTMLAttributes<HTMLSpanElement> {
  /** The rating value. */
  value?: number;
  /** Number of stars to render. @default 5 */
  max?: number;
  /** If your value is on a different scale (e.g. 10), pass it here to normalize. */
  outOf?: number;
  /** Star size. @default "md" */
  size?: 'sm' | 'md' | 'lg';
  /** Append the numeric value. @default false */
  showValue?: boolean;
}

export function RatingStars(props: RatingStarsProps): JSX.Element;
