import { useEffect, useRef, useState } from 'react';
import {
  Activity, Blocks, Boxes, CalendarClock, ChevronRight, ChevronsUpDown, Database,
  FileCode2, History, KeyRound, Layers3, LogOut, Menu, PanelLeftClose, PanelLeftOpen,
  Plug, SquarePlay, Workflow, X,
} from 'lucide-react';
import { NavLink, Outlet, useLocation } from 'react-router';
import { useMediaQuery } from '../ui/useMediaQuery';
import { StudioMark } from './StudioMark';
import { ThemePicker } from './ThemePicker';
import { ChoiceSearch } from '../ui/ChoiceSearch';
import { useApp, useCan, useNamespace, useSession } from './context';
import { useQuery } from '@tanstack/react-query';

const TENANT = [
  { to: '/namespaces', label: 'Namespaces', icon: Boxes },
  { to: '/audit', label: 'Audit log', icon: History },
] as const;

/** What belongs to one namespace: it is in the menu only while a namespace is chosen (UX review 2026-10-14, owner request). */
export const SCOPED = [
  { to: '/workflows', label: 'Workflows', icon: Workflow },
  { to: '/scripts', label: 'Scripts', icon: FileCode2 },
  { to: '/runs', label: 'Runs', icon: SquarePlay },
  { to: '/schedules', label: 'Schedules', icon: CalendarClock },
  { to: '/batches', label: 'Batches', icon: Layers3 },
  { to: '/operations', label: 'Operations', icon: Activity },
  { to: '/database-executions', label: 'Ad hoc database', icon: Database },
  { to: '/connections', label: 'Connections', icon: Plug },
  { to: '/secrets', label: 'Secrets', icon: KeyRound },
  { to: '/integrations', label: 'Integrations', icon: Blocks },
] as const;

const at = (pathname: string, to: string) => pathname === to || pathname.startsWith(`${to}/`);

function pageName(pathname: string): string {
  return [...SCOPED, ...TENANT].find((item) => at(pathname, item.to))?.label ?? 'Studio';
}

/**
 * The frame of every page: skip link, header with the namespace and the session, navigation, main.
 * The menu follows the hierarchy: the tenant's *Namespaces*, then the chosen namespace and, under it,
 * what lives in it. The Studio never chooses a namespace for the person, so until one is chosen the menu
 * offers only the tenant pages.
 */
export function Shell() {
  const { session, ep, namespace } = useApp();
  const { info } = useSession();
  const canAudit = useCan('audit:read');
  const current = useNamespace();
  const location = useLocation();
  const narrow = useMediaQuery('(max-width: 45rem)');
  const [sidebar, setSidebar] = useState(true);
  const [mobileMenu, setMobileMenu] = useState(false);
  const menuButton = useRef<HTMLButtonElement>(null);
  const sidebarLabel = sidebar ? 'Hide sidebar' : 'Show sidebar';
  const showLinks = !narrow || mobileMenu;
  function closeOnEscape(event: React.KeyboardEvent) {
    if (mobileMenu && event.key === 'Escape') {
      setMobileMenu(false);
      menuButton.current?.focus();
    }
  }
  const namespaces = useQuery({ queryKey: ['namespaces'], queryFn: ({ signal }) => ep.namespaces(signal) });

  // A choice remembered from an earlier visit that the tenant does not list any more is forgotten, not replaced.
  const items = namespaces.data?.items;
  useEffect(() => {
    if (items !== undefined && current !== undefined && !items.some((n) => n.slug === current)) namespace.set(undefined);
  }, [items, current, namespace]);
  // While the list is still on its way a remembered choice is the person's own, so its menu is shown.
  const chosen = current !== undefined && (items === undefined || items.some((n) => n.slug === current)) ? current : undefined;
  const scoped = SCOPED.some((item) => at(location.pathname, item.to));

  // After a navigation focus moves to the page, so a keyboard or screen-reader user starts at its top.
  useEffect(() => {
    document.getElementById('main')?.focus({ preventScroll: true });
  }, [location.pathname]);

  return (
    <div className="shell" data-sidebar={narrow || sidebar}>
      <a className="skip-link" href="#main">
        Skip to the content
      </a>
      <aside className="shell-sidebar" aria-label="Studio navigation" id="sidebar" hidden={!sidebar && !narrow}>
        <div className="shell-brand">
          <StudioMark />
          <span>
            <strong>sagat-octopus</strong>
            <small>Workflow Studio</small>
          </span>
          {narrow && (
            <button ref={menuButton} className="shell-tool" type="button" aria-label="Navigation" onKeyDown={closeOnEscape}
              aria-controls="studio-nav" aria-expanded={mobileMenu} onClick={() => setMobileMenu(!mobileMenu)}>
              {mobileMenu ? <X size={19} aria-hidden="true" /> : <Menu size={19} aria-hidden="true" />}
            </button>
          )}
        </div>
        <nav id="studio-nav" aria-label="Main">
          <ul>
            {showLinks && TENANT.filter(item => item.to !== '/audit' || canAudit).map((item) => (
              <li key={item.to}>
                <NavLink to={item.to} onKeyDown={closeOnEscape} onClick={() => setMobileMenu(false)}>
                  <item.icon size={17} aria-hidden="true" />{item.label}
                </NavLink>
              </li>
            ))}
            <li className="shell-scope">
              <div className="shell-namespace">
                <span><label htmlFor="shell-namespace">Namespace</label></span>
                <div className="field-actions">
                  <span className="shell-picker">
                    <select id="shell-namespace" value={chosen ?? ''} onChange={(event) => namespace.set(event.target.value)} aria-label="Namespace" disabled={items?.length === 0}>
                      {chosen === undefined ? (
                        <option value="" disabled>
                          {items?.length === 0 ? 'No namespaces yet' : 'Choose a namespace'}
                        </option>
                      ) : null}
                      {items === undefined && chosen !== undefined ? <option value={chosen}>{chosen}</option> : null}
                      {(items ?? []).map((item) => (
                        <option key={item.id} value={item.slug}>
                          {item.slug}
                        </option>
                      ))}
                    </select>
                    <ChevronsUpDown size={15} aria-hidden="true" />
                  </span>
                  {items && items.length > 1 ? <ChoiceSearch group="namespaces" choices={items.map(item => ({ id: item.slug, name: item.slug }))} value={chosen} onChoose={slug => namespace.set(slug)} /> : null}
                </div>
              </div>
              {chosen !== undefined ? showLinks && (
                <ul className="shell-subnav" aria-label={`In ${chosen}`}>
                  {SCOPED.map((item) => (
                    <li key={item.to}>
                      <NavLink to={item.to} onKeyDown={closeOnEscape} onClick={() => setMobileMenu(false)}>
                        <item.icon size={17} aria-hidden="true" />{item.label}
                      </NavLink>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="shell-hint">Choose a namespace to open its workflows, runs, operations, scripts and integrations.</p>
              )}
            </li>
          </ul>
        </nav>
      </aside>
      <div className="shell-frame">
        <header className="shell-topbar">
          {!narrow && (
            <button className="shell-tool" type="button" title={sidebarLabel} aria-label={sidebarLabel}
              aria-controls="sidebar" aria-expanded={sidebar} onClick={() => setSidebar(!sidebar)}>
              {sidebar ? <PanelLeftClose size={17} aria-hidden="true" /> : <PanelLeftOpen size={17} aria-hidden="true" />}
            </button>
          )}
          <div className="shell-crumb" aria-label="Current location">
            {scoped ? (
              <>
                <span>{current ?? 'No namespace'}</span>
                <ChevronRight size={14} aria-hidden="true" />
              </>
            ) : null}
            <strong>{pageName(location.pathname)}</strong>
          </div>
          <ThemePicker />
          <span className="shell-session" aria-label="Signed in as">
            <span className="shell-avatar" aria-hidden="true">{info?.subject.slice(0, 1).toUpperCase()}</span>
            <span className="shell-user" title={info?.subject}>{info?.subject}</span>
            {' '}
            <span className="badge" data-tone="idle">{info?.role}</span>
          </span>
          <button type="button" className="shell-tool" title="Sign out" aria-label="Sign out" onClick={() => session.signOut('signed-out')}>
            <LogOut size={16} aria-hidden="true" />
          </button>
        </header>
        <main id="main" tabIndex={-1}>
          <Outlet />
        </main>
      </div>
    </div>
  );
}
