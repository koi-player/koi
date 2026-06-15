import * as React from 'react';

/** On/off toggle with a springy thumb. Use for settings like Autoplay, Subtitles. */
export interface SwitchProps extends Omit<React.InputHTMLAttributes<HTMLInputElement>, 'size' | 'type'> {
  /** Trailing label text. */
  label?: string;
  /** Size. @default "md" */
  size?: 'sm' | 'md';
  disabled?: boolean;
}

export function Switch(props: SwitchProps): JSX.Element;
