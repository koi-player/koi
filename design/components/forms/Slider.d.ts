import * as React from 'react';

/** Draggable value slider (volume, brightness, settings). Controlled or uncontrolled. */
export interface SliderProps {
  /** Controlled value. */
  value?: number;
  /** Initial value when uncontrolled. @default 50 */
  defaultValue?: number;
  /** @default 0 */ min?: number;
  /** @default 100 */ max?: number;
  /** @default 1 */ step?: number;
  /** Label shown above the track. */
  label?: string;
  /** Show the formatted current value. @default false */
  showValue?: boolean;
  /** Format the displayed value. @default v => Math.round(v) */
  format?: (v: number) => string;
  /** Fired with the new value on drag / key. */
  onChange?: (v: number) => void;
  className?: string;
}

export function Slider(props: SliderProps): JSX.Element;
