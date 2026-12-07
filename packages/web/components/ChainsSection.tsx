import { catalogStats, countWord, joinNames } from "@/lib/catalog-stats";
import { networkKey } from "@/lib/networks";

const cap = (w: string) => w.charAt(0).toUpperCase() + w.slice(1);

/** Supported chains: what is live, what is being added, and the EVM networks. All numbers come from the catalog. */
export function ChainsSection() {
  const s = catalogStats();
  const live = s.liveChains.length;
  const building = s.buildingChains.length;
  const liveNames = joinNames(s.liveChains.map((c) => c.name));
  const heading = `${liveNames} ${live === 1 ? "is" : "are"} live. ${cap(countWord(building))} more ${building === 1 ? "chain is" : "chains are"} in the catalog.`;
  return (
    <section id="chains" className="band-alt">
      <div className="wrap section" style={{ gap: 40 }}>
        <div className="stack" style={{ gap: 12, maxWidth: 720 }}>
          <span className="eyebrow">Chains</span>
          <h2 className="h2">{heading}</h2>
          <p className="lead" style={{ fontSize: 17 }}>
            {s.live} APIs run on {liveNames} today. {s.planned} more are coming soon
            {building > 0 ? `, including ${joinNames(s.buildingChains.map((c) => c.name))} and cross-chain use` : ""}, and ship as each one passes its test vectors.
          </p>
        </div>
        <div className="chain-grid">
          {s.chains.map((c) => (
            <article key={c.id} className={`card chain-card ${c.status}`}>
              <div className="chain-top">
                <h3 className="h3">{c.name}</h3>
                <span className={`chain-status ${c.status}`}>{c.status === "live" ? "Live" : "Coming soon"}</span>
              </div>
              <dl className="chain-counts">
                <div>
                  <dt>Live</dt>
                  <dd className="num">{c.live}</dd>
                </div>
                <div>
                  <dt>Coming soon</dt>
                  <dd className="num">{c.planned}</dd>
                </div>
              </dl>
              {c.mainnets.length > 0 && (
                <div className="stack" style={{ gap: 10 }}>
                  <span className="faint" style={{ fontSize: 13 }}>
                    {c.mainnets.length} networks, plus {c.testnets.length} test networks
                  </span>
                  <ul className="chips" aria-label={`${c.name} networks`}>
                    {c.mainnets.map((n) => (
                      <li key={n.id} className="chip" title={networkKey(n)}>
                        {n.name} <span className="mono faint">{n.id}</span>
                      </li>
                    ))}
                    {c.testnets.map((n) => (
                      <li key={n.id} className="chip test" title={networkKey(n)}>
                        {n.name} <span className="mono faint">{n.id}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              {c.status === "in-progress" && <p className="muted" style={{ fontSize: 14 }}>Not live yet. {c.planned} APIs are coming soon.</p>}
            </article>
          ))}
        </div>
        <p className="muted" style={{ fontSize: 14 }}>
          {s.multi.planned} chain-agnostic APIs, such as invoice rendering and ledger tools, are coming soon too.
        </p>
      </div>
    </section>
  );
}
