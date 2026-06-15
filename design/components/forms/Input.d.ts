import * as React from 'react';

/** Text / search field with optional icon, label, and validation. */
export interface InputProps extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'size'> {
  /** Floating label above the field. */
  label?: string;
  /** Helper text below the field. */
  hint?: string;
  /** Error message — turns the field red and replaces the hint. */
  error?: string;
  /** Leading icon node (e.g. a search glyph). */
  icon?: React.ReactNode;
  /** Trailing icon node. */
  iconRight?: React.ReactNode;
  /** Height. @default "md" */
  size?: 'sm' | 'md';
  /** Fully rounded — used for the global search bar. @default false */
  pill?: boolean;
  /** Stretch to container width. @default false */
  fullWidth?: boolean;
}

export function Input(props: InputProps): JSX.Element;
