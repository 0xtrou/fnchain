"use client";

import { useEffect, useRef, useState } from "react";

export type AgentDemoProps = {
  prompt: string;
  toolCalls: { name: string; args: string; result: string }[];
  api: string;
  credits: string;
  summary: string;
  note: string;
  headers: [string, string][];
  reply: string;
};

/** One loop of the demo, in ms from the start. Every step is derived from the clock, so a frame never drifts. */
const TYPE_MS = 28;
const LOOP_MS = 16000;

function timeline(promptLen: number, calls: number) {
  const typed = 400 + promptLen * TYPE_MS;
  const think = typed + 300;
  const callStart = (i: number) => think + 900 + i * 1300;
  const callDone = (i: number) => callStart(i) + 900;
  const result = callDone(calls - 1) + 150;
  const header = (i: number) => result + 350 + i * 220;
  const reply = header(3) + 200;
  return { typed, think, callStart, callDone, result, header, reply };
}

/**
 * The landing demo: an agent typing a question, calling Snapfzz through MCP and answering.
 * The content is the real golden vector of the API; only the timing is staged. It runs while
 * it is on screen and shows the finished state under prefers-reduced-motion.
 */
export function AgentDemo(p: AgentDemoProps) {
  const root = useRef<HTMLDivElement>(null);
  const [t, setT] = useState(Number.POSITIVE_INFINITY);

  useEffect(() => {
    const el = root.current;
    if (!el || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let start = performance.now();
    let pausedAt: number | null = null;
    let timer = 0;
    const tick = () => {
      const now = performance.now();
      setT((now - start) % LOOP_MS);
    };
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
    setT(0);
    const io = new IntersectionObserver(([e]) => (e?.isIntersecting ? run() : pause()), { threshold: 0.25 });
    io.observe(el);
    return () => {
      io.disconnect();
      pause();
    };
  }, []);

  const tl = timeline(p.prompt.length, p.toolCalls.length);
  const typedChars = Math.max(0, Math.min(p.prompt.length, Math.floor((t - 400) / TYPE_MS)));
  const typing = t < tl.typed;
  const thinking = t >= tl.think && t < tl.callStart(0);
  const words = p.reply.split(" ");
  const shownWords = t >= tl.reply ? Math.min(words.length, Math.floor((t - tl.reply) / 45) + 1) : 0;
  const fading = t > LOOP_MS - 500 && t < LOOP_MS;
  const on = (cond: boolean) => (cond ? " on" : "");

  return (
    <div ref={root} className={`card demo agent-demo${fading ? " fading" : ""}`}>
      <div>
        <span className="eyebrow">Your agent</span>
        <div className="term" aria-label="An agent calling Snapfzz through MCP">
          <div className="term-bar" aria-hidden="true">
            <i /><i /><i />
            <span>agent · mcp.snapfzz.com</span>
          </div>
          <div className="term-body mono">
            <div className="term-line c"># Add the server once</div>
            <div className="term-line">claude mcp add --transport http snapfzz https://mcp.snapfzz.com/mcp</div>
            <div className="term-line prompt">
              <span className="ghost" aria-hidden="true">&gt; {p.prompt}</span>
              <span className="typed">
                &gt; {p.prompt.slice(0, typedChars)}
                {typing && <span className="caret" aria-hidden="true" />}
              </span>
            </div>
            <div className={`term-line thinking${on(thinking)}`} aria-hidden={!thinking}>
              <span className="spin-dot" /> Thinking
            </div>
            {p.toolCalls.map((c, i) => {
              const started = t >= tl.callStart(i);
              const done = t >= tl.callDone(i);
              return (
                <div key={c.name} className={`tool${on(started)}${done ? " done" : ""}`}>
                  <span className="tool-state" aria-hidden="true" />
                  <span className="k">{c.name}</span> <span className="tool-args">{c.args}</span>
                  <div className="tool-out">→ {c.result}</div>
                </div>
              );
            })}
            <div className={`term-line reply${on(shownWords > 0)}`}>
              <span className="ghost" aria-hidden="true">{p.reply}</span>
              <span className="typed">{words.slice(0, shownWords).join(" ")}</span>
            </div>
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
