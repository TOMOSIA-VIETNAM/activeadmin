import { useEffect, useRef, useState } from 'react';
import { withBase } from '@rspress/core/runtime';
import { FEATURES } from './features';

const LIVE = 'https://activeadmin-demo-0713.onrender.com';

// The six panels of the live demo, one app: path under LIVE and screenshot name.
const USE_CASES = [
  { id: 'ecommerce', title: 'E-commerce', text: 'Fulfilment board, product catalog and stock report.' },
  { id: 'saas', title: 'SaaS billing', text: 'Plans, subscriptions, invoices and revenue at risk.' },
  { id: 'hr', title: 'HR', text: 'Org chart, attendance map, leave requests and payroll.' },
  { id: 'cms', title: 'CMS', text: 'Editorial desk, publishing calendar and search preview.' },
  { id: 'erp', title: 'ERP', text: 'Purchase orders, warehouses and a stock matrix.' },
  { id: 'education', title: 'Education', text: 'Timetable, enrollments and a gradebook.' },
];

function UseCases() {
  return (
    <section className="aa-cases" id="use-cases" aria-labelledby="aa-cases-h">
      <h2 id="aa-cases-h">Use cases</h2>
      <p>
        Six admin panels from one app. Open any of them and sign in as <code>admin@example.com</code> with password{' '}
        <code>demo1234</code>.
      </p>
      <ul className="aa-cases-grid">
        {USE_CASES.map((c) => (
          <li key={c.id}>
            <a href={`${LIVE}/admin-${c.id}`} target="_blank" rel="noreferrer">
              <img src={withBase(`/images/use-${c.id}.jpg`)} alt={`Dashboard of the ${c.title} panel`} width="960" height="600" loading="lazy" />
              <h3>{c.title}</h3>
              <p>{c.text}</p>
              <span>Open the live demo ↗</span>
            </a>
          </li>
        ))}
      </ul>
      <div className="aa-frame aa-cases-video">
        <video
          controls
          muted
          playsInline
          preload="none"
          poster={withBase('/images/use-cases-video.jpg')}
          src={withBase('/videos/use-cases.mp4')}
          aria-label="The six panels in a 27 second video"
          width={1920}
          height={1080}
        />
      </div>
    </section>
  );
}

// Seven lines of a real resource. Each line is [indent, parts]; a part is plain text or [kind, text].
type Part = string | ['s' | 'f' | 'c', string];
const CODE: Part[][] = [
  [['c', '// src/admin/resources.rs']],
  [['f', 'Resource'], '::new::<Entity, ActiveModel>(', ['s', '"products"'], ', ', ['s', '"Products"'], ')'],
  ['    .field(Field::text(', ['s', '"name"'], ').searchable().sortable())'],
  ['    .field(Field::money(', ['s', '"price"'], ').currency_in(', ['s', '"currency"'], '))'],
  ['    .field(Field::boolean(', ['s', '"featured"'], ').toggle())'],
  ['    .scope(', ['s', '"published"'], ', ', ['s', '"Published"'], ', published)'],
  ['    .exportable()'],
];

function CodeStage() {
  return (
    <section className="aa-stage" aria-labelledby="aa-stage-h">
      <h2 id="aa-stage-h">Code in. Screens out.</h2>
      <p>One builder in plain Rust. No routes, serializers or React to write.</p>
      <div className="aa-stage-row">
        <div className="aa-editor">
          <div className="aa-editor-bar">
            <i /><i /><i />
            <span>resources.rs</span>
          </div>
          <pre tabIndex={0}>
            <code>
              {CODE.map((line, n) => (
                <span className="aa-line" key={n}>
                  <span className="aa-ln" aria-hidden="true">{n + 1}</span>
                  {line.map((p, k) => (typeof p === 'string' ? p : <span key={k} className={p[0]}>{p[1]}</span>))}
                  {'\n'}
                </span>
              ))}
            </code>
          </pre>
        </div>
        <a className="aa-result" href={withBase('/lists')} aria-label="Lists and search in the docs">
          <div className="aa-result-bar"><i /><i /><i /><span>localhost:5150/admin/products</span></div>
          <img src={withBase('/images/products-desktop.jpg')} alt="The products list this code produces" width="1440" height="900" loading="lazy" />
        </a>
      </div>
    </section>
  );
}

type Demo = { id: string; label: string; video: string; poster: string; url: string; href: string };

// Recordings of a real shop app built with ActiveAdmin.
const DEMOS: Demo[] = [
  { id: 'search', label: 'Search a list', video: 'products-search', poster: 'products-desktop', url: 'localhost:5150/admin/products', href: '/search-and-filters' },
  { id: 'board', label: 'Move cards on a board', video: 'kanban-move', poster: 'kanban-desktop', url: 'localhost:5150/admin/orders', href: '/views#kanban-board' },
];

function Player() {
  const [active, setActive] = useState(DEMOS[0]);
  const ref = useRef<HTMLVideoElement>(null);
  const visible = useRef(false);

  useEffect(() => {
    const v = ref.current;
    if (!v) return;
    const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
    // Play only while on screen, and never with reduced motion.
    const io = new IntersectionObserver(
      ([e]) => {
        visible.current = e.isIntersecting;
        if (reduce) return;
        if (e.isIntersecting) v.play().catch(() => {});
        else v.pause();
      },
      { threshold: 0.3 },
    );
    io.observe(v);
    return () => io.disconnect();
  }, []);

  const pick = (d: Demo) => {
    setActive(d);
    // The source changes on the next render; start it again if it is on screen.
    requestAnimationFrame(() => {
      const v = ref.current;
      if (v && visible.current && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
        v.load();
        v.play().catch(() => {});
      }
    });
  };

  return (
    <section className="aa-player" aria-labelledby="aa-player-h">
      <h2 id="aa-player-h">See it running</h2>
      <p>Recorded from a shop app built with the code in these docs.</p>
      <div className="aa-tabs" role="tablist" aria-label="Recordings">
        {DEMOS.map((d) => (
          <button key={d.id} type="button" role="tab" aria-selected={d.id === active.id} onClick={() => pick(d)}>
            {d.label}
          </button>
        ))}
      </div>
      <div className="aa-frame">
        <div className="aa-result-bar"><i /><i /><i /><span>{active.url}</span></div>
        <video
          ref={ref}
          muted
          loop
          playsInline
          preload="none"
          poster={withBase(`/images/${active.poster}.jpg`)}
          src={withBase(`/videos/${active.video}.mp4`)}
          aria-label={active.label}
          width={1280}
          height={800}
        />
      </div>
      <a className="aa-more" href={withBase(active.href)}>Read how it works</a>
    </section>
  );
}

export function Demos() {
  return (
    <>
      <UseCases />
      <CodeStage />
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
      <Player />
    </>
  );
}
