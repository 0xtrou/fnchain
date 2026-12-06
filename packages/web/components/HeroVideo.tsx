"use client";
// The launch video in the home hero: plays muted in a loop, and one button turns the sound on
// and starts it from the beginning. Served from /media (about 2 MB, poster first).
import { useRef, useState } from "react";

export function HeroVideo() {
  const ref = useRef<HTMLVideoElement>(null);
  const [sound, setSound] = useState(false);

  const toggle = () => {
    const v = ref.current;
    if (!v) return;
    if (!sound) {
      v.currentTime = 0;
      v.muted = false;
      v.loop = false;
      void v.play();
    } else {
      v.muted = true;
      v.loop = true;
    }
    setSound(!sound);
  };

  return (
    <div className="hero-video">
      <video
        ref={ref}
        src="/media/snapfzz-launch.mp4"
        poster="/media/snapfzz-launch-poster.webp"
        autoPlay
        muted
        loop
        playsInline
        preload="metadata"
        aria-label="Snapfzz in 40 seconds: an agent calls an API, the CLI, perks and draws"
        onEnded={(e) => {
          // After the full play with sound, go back to the silent loop.
          const v = e.currentTarget;
          v.muted = true;
          v.loop = true;
          void v.play();
          setSound(false);
        }}
      />
      <button type="button" className="hero-video-sound" onClick={toggle} aria-pressed={sound}>
        {sound ? "Mute" : "Play with sound"}
      </button>
    </div>
  );
}
