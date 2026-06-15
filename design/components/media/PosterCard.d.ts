import * as React from 'react';

/**
 * Library poster tile — 2:3 by default, 16:9 when `wide`. Hover lifts it,
 * blooms a glass play button, and (for continue-watching) shows a progress bar.
 * Falls back to a tinted gradient placeholder when no `src` is given.
 */
export interface PosterCardProps extends Omit<React.ButtonHTMLAttributes<HTMLButtonElement>, 'title'> {
  /** Media title (also drives the placeholder tint). */
  title: string;
  /** Release year or other primary metadata. */
  year?: string;
  /** Numeric rating shown as ★ N. */
  rating?: number;
  /** Top-left badge node (e.g. a <Badge> for 4K/HDR). */
  badge?: React.ReactNode;
  /** Watch progress 0–100 — shows the violet progress bar. */
  progress?: number;
  /** Artwork URL. Omit for the gradient placeholder. */
  src?: string;
  /** Use a 16:9 landscape tile (episodes, continue-watching). @default false */
  wide?: boolean;
  /** Extra metadata node appended after year/rating. */
  meta?: React.ReactNode;
}

export function PosterCard(props: PosterCardProps): JSX.Element;
