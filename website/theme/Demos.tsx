import { useEffect, useRef } from 'react';
import { withBase } from '@rspress/core/runtime';
import { FEATURES } from './features';

type Demo = { title: string; text: string; video: string; poster: string; href: string; tall?: boolean };

// Recordings of a real shop app built with ActiveAdmin.
const DEMOS: Demo[] = [
  { title: 'Search a list', text: 'Type in the box and the table filters as you go.', video: 'products-search', poster: 'products-desktop', href: '/lists' },
  { title: 'Move cards on a board', text: 'Drag an order to its next status and the record updates.', video: 'kanban-move', poster: 'kanban-desktop', href: '/lists#kanban-board' },
  { title: 'Watch the numbers', text: 'Metrics, charts and tables, with a range picker.', video: 'dashboard', poster: 'dashboard-desktop', href: '/customization#more-than-one-dashboard' },
  { title: 'And on a phone', text: 'The same panel, scrolled on a small screen.', video: 'dashboard-mobile', poster: 'dashboard-mobile', href: '/getting-started', tall: true },
];

function Clip({ demo }: { demo: Demo }) {
  const ref = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const v = ref.current;
    if (!v || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    // Play only while it is on screen.
    const io = new IntersectionObserver(([e]) => (e.isIntersecting ? v.play().catch(() => {}) : v.pause()), { threshold: 0.25 });
    io.observe(v);
    return () => io.disconnect();
  }, []);
  return (
    <video
      ref={ref}
      muted
      loop
      playsInline
      preload="none"
      poster={withBase(`/images/${demo.poster}.jpg`)}
      src={withBase(`/videos/${demo.video}.mp4`)}
      aria-label={demo.title}
    />
  );
}

export function Demos() {
  return (
    <>
      <section className="aa-full" aria-labelledby="aa-full-h">
        <h2 id="aa-full-h">Fully featured</h2>
        <p>Everything a back office needs, in one crate.</p>
        <ul className="aa-full-grid">
          {FEATURES.map((f) => (
            <li key={f.title}>
              <a href={withBase(f.href)}>
                <h3>{f.title}</h3>
                <p>{f.text}</p>
              </a>
            </li>
          ))}
        </ul>
      </section>
      <section className="aa-demos" aria-labelledby="aa-demos-h">
      <h2 id="aa-demos-h">See it running</h2>
      <p>Recorded from a shop app built with the code in these docs.</p>
      <div className="aa-demo-grid">
        {DEMOS.map((d) => (
          <a key={d.video} className={`aa-demo${d.tall ? ' aa-demo--tall' : ''}`} href={withBase(d.href)}>
            <div className="aa-demo-frame">
              <Clip demo={d} />
            </div>
            <h3>{d.title}</h3>
            <p>{d.text}</p>
          </a>
        ))}
      </div>
    </section>
    </>
  );
}
