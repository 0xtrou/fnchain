"use client";

import { useCallback, useEffect, useRef, useState } from "react";

export type AgentDemoProps = {
  prompt: string;
  server: string;
  toolCalls: { name: string; args: string; result: string }[];
  api: string;
  credits: string;
  summary: string;
  note: string;
  headers: [string, string][];
  reply: string;
};

/** Timing of one run, in ms from its start. Every frame is derived from the clock, so nothing drifts. */
const TYPE_MS = 32;
const HOLD_MS = 3500;
const CLEAR_MS = 450;
const SPINNER = ["·", "✢", "✳", "✶", "✻", "✽", "✻", "✶", "✳", "✢"];
const VERBS = ["Thinking", "Calling snapfzz", "Calling snapfzz", "Writing"];

function timeline(promptLen: number, calls: number, words: number) {
  const typed = 500 + promptLen * TYPE_MS;
  const sent = typed + 350;
  const callStart = (i: number) => sent + 1100 + i * 1500;
  const callDone = (i: number) => callStart(i) + 1000;
  const result = callDone(calls - 1) + 150;
  const header = (i: number) => result + 300 + i * 200;
  const reply = callDone(calls - 1) + 700;
  const replied = reply + words * 40;
  const loop = replied + HOLD_MS + CLEAR_MS;
  return { typed, sent, callStart, callDone, result, header, reply, replied, loop };
}

/**
 * The landing demo: an agent terminal where a question is typed, the agent calls Snapfzz
 * through MCP and answers. The content is the real golden vector of the API; only the timing
 * is staged. It loops while on screen, can be replayed, and shows the finished state under
 * prefers-reduced-motion.
 */
export function AgentDemo(p: AgentDemoProps) {
  const root = useRef<HTMLDivElement>(null);
  const restart = useRef<() => void>(() => {});
  const [t, setT] = useState(Number.POSITIVE_INFINITY);
  const words = p.reply.split(" ");
  const tl = timeline(p.prompt.length, p.toolCalls.length, words.length);

  useEffect(() => {
    const el = root.current;
    if (!el || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let start = performance.now();
    let pausedAt: number | null = null;
    let timer = 0;
    const tick = () => setT((performance.now() - start) % tl.loop);
    const run = () => {
      if (timer) return;
      if (pausedAt !== null) start += performance.now() - pausedAt;
      pausedAt = null;
      tick();
      timer = window.setInterval(tick, 40);
    };
    const pause = () => {
      if (!timer) return;
      window.clearInterval(timer);
      timer = 0;
      pausedAt = performance.now();
    };
    restart.current = () => {
      start = performance.now();
      pausedAt = null;
      setT(0);
    };
    setT(0);
    const io = new IntersectionObserver(([e]) => (e?.isIntersecting ? run() : pause()), { threshold: 0.25 });
    io.observe(el);
    return () => {
      io.disconnect();
      pause();
    };
  }, [tl.loop]);

  const replay = useCallback(() => restart.current(), []);

  const done = t >= tl.loop;
  const typedChars = Math.max(0, Math.min(p.prompt.length, Math.floor((t - 500) / TYPE_MS)));
  const sent = t >= tl.sent;
  const shownWords = t >= tl.reply ? Math.min(words.length, Math.floor((t - tl.reply) / 40) + 1) : 0;
  const working = sent && t < tl.replied;
  const stage = p.toolCalls.findIndex((_, i) => t < tl.callDone(i));
  const verb = t >= tl.reply ? VERBS[3] : stage === -1 ? VERBS[3] : t < tl.callStart(0) ? VERBS[0] : VERBS[1 + Math.min(stage, 1)];
  const elapsed = Math.max(0, Math.floor((Math.min(t, tl.replied) - tl.sent) / 1000));
  const tokens = Math.max(0, Math.floor((Math.min(t, tl.replied) - tl.sent) / 9));
  const clearing = !done && t > tl.loop - CLEAR_MS;
  const on = (cond: boolean) => (cond ? " on" : "");
  const glyph = SPINNER[Math.floor(Math.max(0, t) / 110) % SPINNER.length];

  return (
    <div ref={root} className="card demo agent-demo">
      <div>
        <span className="eyebrow">Your agent</span>
        <div className="term" aria-label="An agent calling Snapfzz through MCP">
          <div className="term-bar">
            <i aria-hidden="true" /><i aria-hidden="true" /><i aria-hidden="true" />
            <span aria-hidden="true">agent · mcp.snapfzz.com</span>
            <button type="button" className="term-replay" aria-label="Replay" title="Replay" onClick={replay}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7" /><path d="M3 4v5h5" /></svg>
            </button>
          </div>
          <div className={`term-body mono${clearing ? " clearing" : ""}`}>
            <div className="tui-welcome">
              <span className="k">✻</span> Welcome to your agent
              <div className="tui-dim">MCP · {p.server} · connected · 4 tools</div>
            </div>
            <div className={`tui-msg user${on(sent)}`}>
              <span className="tui-gt">&gt;</span> {p.prompt}
            </div>
            {p.toolCalls.map((c, i) => {
              const started = t >= tl.callStart(i);
              const finished = t >= tl.callDone(i);
              return (
                <div key={c.name} className={`tui-msg tool${on(started)}${finished ? " done" : ""}`}>
                  <span className="tui-dot" aria-hidden="true">⏺</span>
                  <span>
                    <b>{p.server} - {c.name}</b> <span className="tui-dim">(MCP)</span>({c.args})
                  </span>
                  <span className="tui-out">
                    <span aria-hidden="true">⎿</span>
                    <span>{finished ? c.result : "Running…"}</span>
                  </span>
                </div>
              );
            })}
            <div className={`tui-msg reply${on(shownWords > 0)}`}>
              <span className="tui-dot" aria-hidden="true">⏺</span>
              <span className="tui-reply">
                <span className="ghost" aria-hidden="true">{p.reply}</span>
                <span className="typed">{words.slice(0, shownWords).join(" ")}</span>
              </span>
            </div>
            <div className="tui-status" aria-hidden="true">
              {working ? (
                <>
                  <span className="k tui-spin">{glyph}</span>{" "}
                  <span className="tui-verb">{verb}…</span>{" "}
                  <span className="tui-dim">({elapsed}s · ↓ {tokens} tokens · esc to interrupt)</span>
                </>
              ) : sent ? (
                <span className="tui-dim">✻ Done in {((tl.replied - tl.sent) / 1000).toFixed(1)}s</span>
              ) : (
                " "
              )}
            </div>
            <div className={`tui-input${on(!sent && t >= 0)}`}>
              <span className="tui-gt">&gt;</span>
              <span className="tui-typed">
                <span className="ghost" aria-hidden="true">{p.prompt}&nbsp;</span>
                <span>
                  {sent ? "" : p.prompt.slice(0, typedChars)}
                  <span className="caret" aria-hidden="true" />
                </span>
              </span>
            </div>
            <div className="tui-hint tui-dim" aria-hidden="true">? for shortcuts</div>
          </div>
        </div>
      </div>
      <div>
        <span className="eyebrow">Result</span>
        <div className={`card demo-result${on(t >= tl.result)}`}>
          <div className="row" style={{ justifyContent: "space-between", gap: 12 }}>
            <span className="mono">{p.api}</span>
            <span className="pill credit-pill">{p.credits} credits</span>
          </div>
          <p style={{ fontSize: 16, lineHeight: "26px" }}>{p.summary}</p>
          <p className="muted" style={{ fontSize: 14 }}>{p.note}</p>
        </div>
        <div className="card resp-headers mono" aria-label="Response headers over HTTP">
          {p.headers.map(([k, v], i) => (
            <div key={k} className={`hdr${on(t >= tl.header(i))}`}>
              <span className="hk">{k}:</span>
              <span>{v}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
