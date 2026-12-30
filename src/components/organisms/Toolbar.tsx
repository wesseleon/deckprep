// The main window's toolbar. On macOS the buttons are a native NSToolbar (see native/Toolbar.swift)
// and this draws only the title; on Windows and Linux it draws the controls too.
import { GROUPS, type GroupBy, type ViewMode } from "../../filters";
import { Button, Icon, Popup, Spinner, type IconName } from "../atoms";
import { SearchField } from "../molecules";

interface Props {
  native: boolean;
  title: string;
  subtitle: string;
  query: string;
  onQuery: (q: string) => void;
  busy: string | null;
  scope: string;
  applyCount: number;
  /** Sets, gigs or crates to write even when no track needs it. */
  planDirty?: boolean;
  canAct: boolean;
  view: ViewMode;
  onView: (v: ViewMode) => void;
  group: GroupBy;
  onGroup: (g: GroupBy) => void;
  onAnalyze: () => void;
  onLookup: () => void;
  onAi: () => void;
  onSettings: () => void;
  onApply: () => void;
}

export const VIEWS: { id: ViewMode; label: string; icon: IconName }[] = [
  { id: "icons", label: "Icons", icon: "grid" },
  { id: "list", label: "List", icon: "rows" },
];

export function Toolbar(p: Props) {
  return (
    <header className={p.native ? "toolbar toolbar--native" : "toolbar"} data-tauri-drag-region>
      <div className="toolbar__title" data-tauri-drag-region>
        <h1>{p.title}</h1>
        <p>{p.busy ? <><Spinner /> {p.busy}</> : p.subtitle}</p>
      </div>
      {!p.native && (
        <div className="toolbar__actions">
          <div className="segmented" role="radiogroup" aria-label="View">
            {VIEWS.map((v) => (
              <button key={v.id} type="button" role="radio" aria-checked={p.view === v.id} className={p.view === v.id ? "segmented__item segmented__item--on" : "segmented__item"} onClick={() => p.onView(v.id)} title={`as ${v.label}`} aria-label={`as ${v.label}`}>
                <Icon name={v.icon} />
              </button>
            ))}
          </div>
          <Popup label="Group by" value={p.group} options={GROUPS.map((g) => ({ value: g.id, label: g.id === "none" ? "No groups" : `By ${g.label}` }))} onChange={(v) => p.onGroup(v as GroupBy)} />
          <div className="toolbar__group">
            <Button icon="wave" onClick={p.onAnalyze} disabled={!p.canAct || !!p.busy} title={`Detect BPM, key and beat grid for ${p.scope}`}>
              Analyze
            </Button>
            <Button icon="lookup" onClick={p.onLookup} disabled={!p.canAct || !!p.busy} title={`Find details and covers for ${p.scope}`}>
              Find Info
            </Button>
            <Button icon="sparkle" onClick={p.onAi} disabled={!p.canAct || !!p.busy} title={`Let the AI clean up messy names for ${p.scope}`}>
              Fix Names
            </Button>
          </div>
          <SearchField value={p.query} onChange={p.onQuery} placeholder="Search tracks" />
          <Button icon="gear" variant="plain" onClick={p.onSettings} title="Settings" aria-label="Settings" />
          <Button variant="primary" onClick={p.onApply} disabled={!p.canAct || (p.applyCount === 0 && !p.planDirty) || !!p.busy}>
            {p.applyCount > 0 ? <>Apply <span key={p.applyCount} className="toolbar__count">{p.applyCount}</span></> : p.planDirty ? "Apply" : "Up to Date"}
          </Button>
        </div>
      )}
    </header>
  );
}
