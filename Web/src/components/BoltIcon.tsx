export function BoltIcon({ size = 16, filled = false, className }: { size?: number; filled?: boolean; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={className}
    >
      <path d="M13.6 2.6 5.2 13.4h6.1l-1.1 8 8.6-11h-6z" />
    </svg>
  );
}
