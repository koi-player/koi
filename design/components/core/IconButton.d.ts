import * as React from 'react';

/** Square or round icon-only button. Workhorse of player controls and toolbars. */
export interface IconButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  /** Visual style. @default "ghost" */
  variant?: 'ghost' | 'solid' | 'glass' | 'brand';
  /** Size. @default "md" */
  size?: 'sm' | 'md' | 'lg';
  /** Fully rounded (circular). @default false */
  round?: boolean;
  /** Toggle/active state — violet tint. @default false */
  active?: boolean;
  /** Accessible label (also the tooltip title). */
  label?: string;
  /** Icon node — a Lucide <svg> or similar. */
  children?: React.ReactNode;
}

export function IconButton(props: IconButtonProps): JSX.Element;
