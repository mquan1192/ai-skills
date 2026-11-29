import {useState, type ReactNode} from 'react';
import './patterns.css';

type Item = {href: string; label: string; icon: ReactNode};
type Props = {items: Item[]; currentHref: string; children: ReactNode};
/** Desktop shell only. Below 768px integrate the host's accessible modal drawer. */
export function SidebarShell({items, currentHref, children}: Props) {
  const [compact, setCompact] = useState(false);
  return <div className={`shell${compact ? ' is-compact' : ''}`}>
    <aside className="sidebar" aria-label="Workspace">
      <button className="rail-toggle" aria-expanded={!compact} aria-controls="workspace-nav"
        aria-label={compact ? 'Expand sidebar' : 'Collapse sidebar'} onClick={() => setCompact(v => !v)}>
        <span aria-hidden="true">⇤</span><span className="nav-label">Navigation</span>
      </button>
      <nav id="workspace-nav" aria-label="Main navigation">
        {items.map(item => <a key={item.href} href={item.href}
          aria-current={item.href === currentHref ? 'page' : undefined} aria-label={item.label}>
          <span className="nav-icon" aria-hidden="true">{item.icon}</span>
          <span className="nav-label" aria-hidden="true">{item.label}</span>
        </a>)}
      </nav>
    </aside>
    <div className="workspace">{children}</div>
  </div>;
}
