import { Link, NavLink, Route, Routes, useLocation } from 'react-router-dom';
import { SpecSidebar } from './components/spec-sidebar';
import { SpecsIndexPage } from './pages/specs-index-page';
import { SpecDetailPage } from './pages/spec-detail-page';
import { TasksPage } from './pages/tasks-page';

const navClass = ({ isActive }: { isActive: boolean }) =>
  `rounded px-2.5 py-1 text-sm transition ${isActive ? 'bg-slate-100 text-slate-900' : 'text-slate-500 hover:text-slate-900'}`;

export function App() {
  // The board needs the full width; the spec tree would only take columns from it.
  const isBoard = useLocation().pathname.startsWith('/tasks');
  const width = isBoard ? 'max-w-screen-2xl' : 'max-w-6xl';

  return (
    <div className="flex min-h-screen flex-col bg-slate-50">
      <header className="border-b border-slate-200 bg-white">
        <div className={`mx-auto flex ${width} items-center gap-2 px-6 py-4`}>
          <Link to="/" className="flex items-center gap-2 font-semibold text-slate-900">
            <span className="grid h-7 w-7 place-items-center rounded-md bg-slate-900 text-sm text-white">
              §
            </span>
            Spec Hub
          </Link>
          <nav className="ml-4 flex gap-1">
            <NavLink to="/" end className={navClass}>
              Specs
            </NavLink>
            <NavLink to="/tasks" className={navClass}>
              Tasks
            </NavLink>
          </nav>
          <span className="ml-auto text-xs text-slate-400">Carousel Marketplace · Spec-First</span>
        </div>
      </header>

      <div className={`mx-auto flex w-full ${width} flex-1 gap-8 px-6 py-10`}>
        {isBoard ? null : (
          <aside className="hidden w-64 shrink-0 lg:block">
            <div className="sticky top-6">
              <SpecSidebar />
            </div>
          </aside>
        )}

        <main className="min-w-0 flex-1">
          <Routes>
            <Route path="/" element={<SpecsIndexPage />} />
            <Route path="/tasks" element={<TasksPage />} />
            {/* Slugs nest by folder, so the splat has to swallow the whole path. */}
            <Route path="/specs/*" element={<SpecDetailPage />} />
          </Routes>
        </main>
      </div>

      <footer className="border-t border-slate-200 py-6 text-center text-xs text-slate-400">
        Drop a <code>.md</code> file into <code>specs/</code> to publish a spec.
      </footer>
    </div>
  );
}
