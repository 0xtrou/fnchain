import Link from "next/link";

export function Logo({ href = "/" }: { href?: string }) {
  return (
    <Link href={href} className="logo">
      <span className="mark" aria-hidden="true" />
      Gumpbox API
    </Link>
  );
}
