import * as React from 'react';

/** Genre / filter chip. Optionally selectable or removable. */
export interface TagProps extends React.HTMLAttributes<HTMLSpanElement> {
  /** Selected (filter active) state. @default false */
  selected?: boolean;
  /** When provided, renders an × and fires on remove. */
  onRemove?: (e: React.MouseEvent) => void;
  /** Makes the tag clickable (filter toggle). */
  onClick?: (e: React.MouseEvent) => void;
  children?: React.ReactNode;
}

export function Tag(props: TagProps): JSX.Element;
