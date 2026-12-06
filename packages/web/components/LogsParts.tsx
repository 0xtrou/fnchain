import type { ReactNode } from "react";
import type { LogSort } from "@/lib/api/types";
import { Skeleton, SkText } from "./Skeleton";

/** Columns of the logs table, in order. The widths are fixed, so the loading skeleton and the real table line up. */
export type LogColumn = { id: LogSort | "actions"; label: string; w: number; right?: boolean; frozen?: "start" | "end" };
export const LOG_COLUMNS: LogColumn[] = [
  { id: "request_id", label: "Request id", w: 176, frozen: "start" },
  { id: "ts", label: "Time", w: 176, right: true },
  { id: "method", label: "Method", w: 84 },
  { id: "path", label: "Path", w: 260 },
  { id: "api_id", label: "API", w: 190 },
  { id: "status", label: "Status", w: 210 },
  { id: "credits", label: "Credits", w: 92, right: true },
  { id: "latency_ms", label: "Latency", w: 96, right: true },
  { id: "key", label: "Key", w: 140 },
  { id: "channel", label: "Channel", w: 92 },
  { id: "mode", label: "Mode", w: 84 },
  { id: "actions", label: "Actions", w: 88, frozen: "end", right: true },
];
const TABLE_MIN = LOG_COLUMNS.reduce((n, c) => n + c.w, 0);

export const FACET_LABELS = ["API", "Status", "Key", "Channel", "Mode", "Time range"];

export function ColGroup() {
  return (
    <colgroup>
      {LOG_COLUMNS.map((c) => <col key={c.id} style={{ width: c.w }} />)}
    </colgroup>
  );
}

export const tableStyle = { minWidth: TABLE_MIN };
export const frozenClass = (c: LogColumn) => (c.frozen === "start" ? "fz-s" : c.frozen === "end" ? "fz-e" : "");

type IconProps = { size?: number };
const svg = (size: number, children: ReactNode) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>
);
export const SearchIcon = ({ size = 14 }: IconProps) => svg(size, <path d="M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5" />);
export const CloseIcon = ({ size = 14 }: IconProps) => svg(size, <path d="M6 6l12 12M18 6L6 18" />);
export const CopyIcon = ({ size = 16 }: IconProps) => svg(size, <path d="M9 9h11v11H9zM5 15V5h10" />);
export const CheckIcon = ({ size = 16 }: IconProps) => svg(size, <path d="M5 12.5l4.5 4.5L19 7.5" />);
export const OpenIcon = ({ size = 16 }: IconProps) => svg(size, <path d="M14 4h6v6M20 4l-9 9M18 14v5H5V6h5" />);
export const ArrowUp = ({ size = 12 }: IconProps) => svg(size, <path d="M12 19V5M6 11l6-6 6 6" />);
export const ArrowDown = ({ size = 12 }: IconProps) => svg(size, <path d="M12 5v14M6 13l6 6 6-6" />);
export const PlusIcon = ({ size = 12 }: IconProps) => svg(size, <path d="M12 5v14M5 12h14" />);

/** Bones for the table rows, in the real column widths. */
export function LogRowsSkeleton({ rows }: { rows: number }) {
  const cell = (c: LogColumn, i: number): ReactNode => {
    switch (c.id) {
      case "status": return <Skeleton w={52} h={22} r={999} style={{ display: "inline-block", verticalAlign: "middle" }} />;
      case "actions": return <span className="lg-acts"><Skeleton w={32} h={32} r={6} /><Skeleton w={32} h={32} r={6} /></span>;
      default: return <SkText w={Math.round((c.w - 40) * (1 - ((i * 7) % 4) * 0.12))} />;
    }
  };
  return (
    <tbody>
      {Array.from({ length: rows }, (_, r) => (
        <tr key={r}>
          {LOG_COLUMNS.map((c) => (
            <td key={c.id} className={`${c.right ? "r" : ""} ${frozenClass(c)}`.trim()}>{cell(c, r)}</td>
          ))}
        </tr>
      ))}
    </tbody>
  );
}

/** The toolbar's controls as they are, with the real facet names: only the data is a bone. */
export function LogsToolbarSkeleton() {
  return (
    <div className="lg-toolbar">
      <div className="lg-search"><SearchIcon /><input disabled placeholder="Search request id or path" aria-label="Search request id or path" /></div>
      <div className="lg-facets">
        {FACET_LABELS.map((l) => (
          <span key={l} className="lg-facet"><PlusIcon />{l}</span>
        ))}
      </div>
      <span className="lg-count"><SkText w={110} /></span>
    </div>
  );
}
