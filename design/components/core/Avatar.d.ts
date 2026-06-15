import * as React from 'react';

/** User / profile avatar. Falls back to gradient initials when no image is given. */
export interface AvatarProps extends React.HTMLAttributes<HTMLSpanElement> {
  /** Full name — used for initials and tint when no `src`. */
  name?: string;
  /** Image URL. */
  src?: string;
  /** Size. @default "md" */
  size?: 'sm' | 'md' | 'lg' | 'xl';
  /** Violet selection ring (active profile). @default false */
  ring?: boolean;
  /** Online status dot. @default false */
  status?: boolean;
}

export function Avatar(props: AvatarProps): JSX.Element;
