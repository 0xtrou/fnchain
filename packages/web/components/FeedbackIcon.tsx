const paths = {
  back: "M15 5l-7 7 7 7",
  send: "M21 3L10 14M21 3l-7 18-4-8-8-4z",
  close: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8.5 12.5l2.5 2.5 4.5-5",
  reopen: "M20 12a8 8 0 1 1-2.3-5.6M20 4v5h-5",
  search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5",
  chat: "M4 5h16v11H9l-5 4zM8 9h8M8 12h5",
} as const;

export type FeedbackIconName = keyof typeof paths;

/** Line icons of the Feedback page. Decorative: the button or field around them carries the name. */
export function FeedbackIcon({ name, size = 16 }: { name: FeedbackIconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ flex: "none" }}>
      <path d={paths[name]} />
    </svg>
  );
}
