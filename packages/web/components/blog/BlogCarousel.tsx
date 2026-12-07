"use client";
import Link from "next/link";
import { useCallback, useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { CardPost } from "@/lib/blog/card";
import { PostCover } from "./PostCover";
import { PostMeta } from "./PostCard";

const INTERVAL_MS = 7000;

const Chevron = ({ dir }: { dir: "l" | "r" }) => (
  <svg width="18" height="18" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d={dir === "l" ? "M10 3L5 8l5 5" : "M6 3l5 5-5 5"} />
  </svg>
);

/** Featured posts. A scroll-snap track, so swipe and trackpad scrolling are native; buttons, dots and arrow keys move it too. */
export function BlogCarousel({ posts }: { posts: CardPost[] }) {
  const track = useRef<HTMLDivElement>(null);
  const [index, setIndex] = useState(0);
  const [reduced, setReduced] = useState(true);
  const [paused, setPaused] = useState(false); // hover, focus or touch
  const [stopped, setStopped] = useState(false); // chosen with the play/pause button
  const count = posts.length;

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const sync = (): void => setReduced(mq.matches);
    sync();
    mq.addEventListener("change", sync);
    return () => mq.removeEventListener("change", sync);
  }, []);

  const goTo = useCallback(
    (i: number): void => {
      const el = track.current;
      if (!el) return;
      const next = (i + count) % count;
      el.scrollTo({ left: next * el.clientWidth, behavior: reduced ? "auto" : "smooth" });
      setIndex(next);
    },
    [count, reduced],
  );

  const onScroll = useCallback((): void => {
    const el = track.current;
    if (!el || el.clientWidth === 0) return;
    setIndex(Math.round(el.scrollLeft / el.clientWidth));
  }, []);

  const playing = !reduced && !stopped && !paused && count > 1;
  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => {
      if (!document.hidden) goTo(index + 1);
    }, INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [playing, index, goTo]);

  const onKey = (e: KeyboardEvent): void => {
    const target: Record<string, number> = { ArrowRight: index + 1, ArrowLeft: index - 1, Home: 0, End: count - 1 };
    const to = target[e.key];
    if (to === undefined) return;
    e.preventDefault();
    goTo(to);
  };

  return (
    <section
      className="bhero-car"
      aria-roledescription="carousel"
      aria-label="Featured posts"
      onKeyDown={onKey}
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setPaused(false); }}
      onTouchStart={() => setPaused(true)}
      onTouchEnd={() => setPaused(false)}
    >
      <div className="bhero-track" ref={track} onScroll={onScroll} aria-live={playing ? "off" : "polite"}>
        {posts.map((p, i) => (
          <div key={p.slug} className="bhero-slide" role="group" aria-roledescription="slide" aria-label={`${i + 1} of ${count}`}>
            <PostCover slug={p.slug} title={p.title} category={p.category} size="hero" priority={i === 0} />
            <div className="bhero-copy">
              <span className="bkicker">{p.category}{i === 0 ? " · Latest" : ""}</span>
              <h2 className="bhero-title">
                <Link href={`/blog/${p.slug}`} tabIndex={i === index ? 0 : -1}>{p.title}</Link>
              </h2>
              <p className="bhero-sum">{p.summary}</p>
              <PostMeta p={p} />
              <Link href={`/blog/${p.slug}`} className="bhero-read" tabIndex={i === index ? 0 : -1} aria-hidden={i === index ? undefined : true}>Read post <span aria-hidden="true">→</span></Link>
            </div>
          </div>
        ))}
      </div>
      {count > 1 && (
        <div className="bhero-ctl">
          <div className="bhero-dots" role="group" aria-label="Choose a slide">
            {posts.map((p, i) => (
              <button key={p.slug} type="button" className="bhero-dot" aria-label={`Go to slide ${i + 1}`} aria-current={i === index ? "true" : undefined} onClick={() => goTo(i)} />
            ))}
          </div>
          <div className="bhero-btns">
            {!reduced && (
              <button type="button" className="icon-btn" aria-label={stopped ? "Start automatic rotation" : "Stop automatic rotation"} aria-pressed={stopped} onClick={() => setStopped((s) => !s)}>
                <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">{stopped ? <path d="M4 2.5v11l9-5.5z" /> : <path d="M4 2.5h3v11H4zM9 2.5h3v11H9z" />}</svg>
              </button>
            )}
            <button type="button" className="icon-btn" aria-label="Previous slide" onClick={() => goTo(index - 1)}><Chevron dir="l" /></button>
            <button type="button" className="icon-btn" aria-label="Next slide" onClick={() => goTo(index + 1)}><Chevron dir="r" /></button>
          </div>
        </div>
      )}
    </section>
  );
}
