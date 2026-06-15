import * as React from 'react';

/** Compact status / metadata pill. Use for quality (4K, HDR), status, and live indicators. */
export interface BadgeProps extends React.HTMLAttributes<HTMLSpanElement> {
  /** Color/role. @default "neutral" */
  tone?: 'neutral' | 'brand' | 'solid' | 'success' | 'warning' | 'danger' | 'live' | 'rating' | 'hdr' | 'quality';
  /** Size. @default "md" */
  size?: 'md' | 'lg';
  /** Show a leading status dot (auto-on for `live`). @default false */
  dot?: boolean;
  children?: React.ReactNode;
}

export function Badge(props: BadgeProps): JSX.Element;
