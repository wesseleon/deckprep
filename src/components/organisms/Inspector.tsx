import { player, usePlayer, usePlayerTime } from "../../player";
import { useWaveform } from "../../waveform";
import { popupMenu } from "../../contextMenu";
import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, CAMELOT, changedFields, cuesChanged, formatCue, HOT_CUE_LETTERS, type CuePoint, formatDuration, keyLabel, type Settings, type Tags, type TrackItem, hotCueStyle } from "../../api";
import { Badge, Button, Icon, Popup, Switch, TextField } from "../atoms";
import { CandidateRow, CoverArt, FieldGroup, FormNote, FormRow, FormRows, LoudnessMeter, Waveform } from "../molecules";
import { QUALITY_TIERS, qualityChecked, qualityIssues, qualityView, type QualityView } from "../../quality";

interface Props {
  tracks: TrackItem[];
  notation: Settings["keyNotation"];
  busy: boolean;
  onSave: (t: TrackItem, proposed: Tags, skip: boolean) => void;
  onBulk: (ids: string[], field: keyof Tags | "skip", value: unknown) => void;
  onRevert: (id: string) => void;
  onCandidate: (id: string, index: number, withArt: boolean) => void;
  onChooseArt: (id: string) => void;
  onArtData: (id: string, bytes: Uint8Array) => void;
  onArtUrl: (id: string, url: string) => void;
  /** A SoundCloud track link: its cover and details for this file. */
  onSoundcloud: (id: string, url: string) => void;
  onClearArt: (id: string) => void;
  onReveal: (path: string) => void;
  onCues: (id: string, cues: CuePoint[]) => void;
  onSuggestCues: (id: string) => void;
  /** Turns favourite on or off for these tracks. */
  onFavorite: (ids: string[], on: boolean) => void;
  /** Measures loudness, energy and quality of these tracks. */
  onCheck: (ids: string[]) => void;
  /** The stick's median loudness, LUFS, for the meter's tick. */
  loudnessMedian: number | null;
  /** Sections turned off in Settings → View. */
  hidden?: string[];
}

/** The hot cue edits both inspectors offer. */
export const hotCues = {
  list: (t: TrackItem) => (t.cues ?? []).filter((c) => c.slot > 0).sort((a, b) => a.slot - b.slot),
  freeSlot: (t: TrackItem) => [1, 2, 3, 4, 5, 6, 7, 8].find((n) => !(t.cues ?? []).some((c) => c.slot === n)) ?? null,
  /** Sets hot cue `slot` (or the next free one) at the playhead; null when the track isn't loaded. */
  set(t: TrackItem, slot: number | null = null): CuePoint[] | null {
    const at = player.positionOf(t.id);
    const n = slot ?? hotCues.freeSlot(t);
    if (at === null || n === null) return null;
    const rest = (t.cues ?? []).filter((c) => c.slot !== n);
    return [...rest, { slot: n, ms: Math.round(at * 1000), loopEndMs: null, comment: "", color: 0 }];
  },
  clear: (t: TrackItem, slot: number) => (t.cues ?? []).filter((c) => c.slot !== slot),
  /** Quick check: a few seconds from each hot cue, or from spots through the track. */
  check(t: TrackItem) {
    player.quickCheck(t, hotCues.list(t).map((c) => c.ms / 1000));
  },
  jump(t: TrackItem, slot: number) {
    const c = (t.cues ?? []).find((c) => c.slot === slot);
    if (c) player.playFrom(t, c.ms / 1000);
  },
};

/** The 3-band waveform over the hot cue strip; a click plays from there. */
function CueWaveform({ t, loaded, duration }: { t: TrackItem; loaded: boolean; duration: number }) {
  const data = useWaveform(t);
  const time = usePlayerTime();
  if (!data || !duration) return null;
  return <Waveform data={data} position={loaded ? Math.min(1, time / duration) : null} onSeek={(at) => player.playFrom(t, at * duration)} label={`Waveform of ${t.proposed.title || t.fileName}`} />;
}

function HotCues({ t, onCues, onSuggest }: { t: TrackItem; onCues: Props["onCues"]; onSuggest: Props["onSuggestCues"] }) {
  const pl = usePlayer();
  const loaded = pl.track?.id === t.id;
  const checking = loaded && pl.checking;
  const by = new Map(hotCues.list(t).map((c) => [c.slot, c]));
  const duration = (t.analysis?.duration || t.info.duration) * 1000;
  return (
    <FieldGroup title="Hot Cues">
      <div className="hot-cues">
        <CueWaveform t={t} loaded={loaded} duration={duration / 1000} />
        {by.size > 0 && duration > 0 && (
          <div className="hot-cues__strip" aria-hidden>
            {[...by.values()].map((c) => (
              <span key={c.slot} className="hot-cues__mark" style={{ ...hotCueStyle(c.slot), left: `${Math.min(100, (c.ms / duration) * 100)}%` }}>
                {HOT_CUE_LETTERS[c.slot - 1]}
              </span>
            ))}
          </div>
        )}
        <div className="hot-cues__pads">
          {[1, 2, 3, 4, 5, 6, 7, 8].map((slot) => {
            const c = by.get(slot);
            const letter = HOT_CUE_LETTERS[slot - 1];
            return (
              <button
                key={slot}
                type="button"
                className={c ? "hot-cues__pad hot-cues__pad--set" : "hot-cues__pad"}
                style={c ? hotCueStyle(slot) : undefined}
                disabled={!c && !loaded}
                onClick={() => {
                  if (c) return hotCues.jump(t, slot);
                  const next = hotCues.set(t, slot);
                  if (next) onCues(t.id, next);
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  if (c) popupMenu([{ text: "Play from Here", action: () => hotCues.jump(t, slot) }, { text: "Set Here Instead", enabled: loaded, action: () => { const n = hotCues.set(t, slot); if (n) onCues(t.id, n); } }, "-", { text: `Remove Hot Cue ${letter}`, action: () => onCues(t.id, hotCues.clear(t, slot)) }]).catch(() => {});
                }}
                title={c ? `Hot cue ${letter} at ${formatCue(c.ms)}. Click to play from here.` : loaded ? `Set hot cue ${letter} here` : `Play the track to set hot cue ${letter}`}
                aria-label={c ? `Hot cue ${letter}, ${formatCue(c.ms)}` : `Hot cue ${letter}, not set`}
              >
                <strong>{letter}</strong>
                <span>{c ? formatCue(c.ms) : "–"}</span>
              </button>
            );
          })}
        </div>
      </div>
      <div className="hot-cues__actions">
        <Button onClick={() => onSuggest(t.id)} title="Sets A–H at the intro, drops, breakdowns and outro, found from the beat grid and waveform">
          {by.size ? "Suggest Again" : "Suggest Hot Cues"}
        </Button>
        <Button onClick={() => (checking ? player.stopQuickCheck() : hotCues.check(t))} title="Plays a few seconds from each hot cue, or from spots through the track">
          {checking ? `Stop Check (${checking.at} of ${checking.of})` : "Quick Check"}
        </Button>
      </div>
      <FormNote>{loaded ? "Click an empty pad to set it here." : "Play the track to set hot cues."} Shift-1–8 sets, 1–8 jumps.</FormNote>
    </FieldGroup>
  );
}

type TextKey = "title" | "artist" | "albumArtist" | "album" | "genre" | "label" | "remixer" | "comment" | "isrc";
type NumKey = "trackNumber" | "discNumber" | "year" | "bpm";


/** The relative major or minor of a Camelot key: same number, other letter. */
const relative = (k: string) => (/^\d+[AB]$/.test(k) ? k.slice(0, -1) + (k.endsWith("A") ? "B" : "A") : "its relative key");

const show = (v: unknown) => (v === null || v === undefined ? "" : String(v));

function useDraft(t: TrackItem) {
  const [draft, setDraft] = useState<Tags>(t.proposed);
  useEffect(() => setDraft(t.proposed), [t.proposed]);
  return [draft, setDraft] as const;
}

/** Paste a SoundCloud track link: its cover and details for this file, no account needed. */
function SoundcloudLink({ t, busy, onLookUp }: { t: TrackItem; busy: boolean; onLookUp: (url: string) => void }) {
  const [url, setUrl] = useState(() => t.candidates.find((c) => c.source === "soundcloud")?.url ?? "");
  const ok = /soundcloud\.com\/./i.test(url);
  return (
    <FieldGroup title="Not Found?">
      <div className="find-link">
        <span className="find-link__field text-field">
          <Icon name="link" small />
          <input
            placeholder="Paste a SoundCloud link"
            value={url}
            onChange={(e) => setUrl(e.target.value.trim())}
            onKeyDown={(e) => e.key === "Enter" && ok && !busy && onLookUp(url)}
            aria-label="Find this track by its SoundCloud link"
          />
        </span>
        <Button variant="primary" disabled={!ok || busy} onClick={() => onLookUp(url)} title="Takes the track’s cover, title, artist, genre and year from its SoundCloud page">
          {busy ? "Finding…" : "Find"}
        </Button>
      </div>
      <p className="find-link__hint">Paste the song’s SoundCloud page and Deckprep takes its cover and details from there.</p>
    </FieldGroup>
  );
}

function Single({ t, notation, busy, onSave, onRevert, onCandidate, onChooseArt, onArtData, onArtUrl, onSoundcloud, onClearArt, onReveal, onCues, onSuggestCues, onFavorite, onCheck, loudnessMedian, hidden = [] }: Omit<Props, "tracks" | "onBulk"> & { t: TrackItem }) {
  const on = (section: string) => !hidden.includes(section);
  const pl = usePlayer();
  const playing = pl.track?.id === t.id && pl.playing;
  const [draft, setDraft] = useDraft(t);
  const changed = new Set(changedFields(t));
  const commit = (next: Tags = draft) => {
    if (JSON.stringify(next) !== JSON.stringify(t.proposed)) onSave(t, next, t.skip);
  };
  const was = (k: keyof Tags) => (changed.has(k) ? show(k === "key" && t.current.key ? keyLabel(t.current.key, notation) : t.current[k]) : undefined);
  const text = (k: TextKey, label: string) => (
    <FormRow key={k} label={label} was={was(k)}>
      <TextField
        className="form-row__input"
        placeholder="—"
        value={draft[k]}
        onChange={(e) => setDraft({ ...draft, [k]: e.target.value })}
        onBlur={() => commit()}
        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      />
    </FormRow>
  );
  const num = (k: NumKey, label: string, step = 1) => (
    <FormRow key={k} label={label} was={was(k)}>
      <TextField
        className="form-row__input"
        placeholder="—"
        inputMode="decimal"
        value={show(draft[k])}
        onChange={(e) => {
          const raw = e.target.value.replace(",", ".");
          const v = raw.trim() === "" ? null : step < 1 ? parseFloat(raw) : parseInt(raw, 10);
          setDraft({ ...draft, [k]: v === null || Number.isNaN(v) ? null : v });
        }}
        onBlur={() => commit()}
        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      />
    </FormRow>
  );
  const a = t.analysis;
  const keys = [{ value: "", label: "None" }, ...CAMELOT.map((c) => ({ value: c, label: notation === "musical" ? `${keyLabel(c, notation)} (${c})` : `${c} (${keyLabel(c, "musical")})` }))];
  const art = t.proposedArt ?? t.currentArt;

  return (
    <div className="inspector__content">
      {/* The cover large, with what it is underneath, as in Music's song info. Paste or drop to replace it. */}
      <header className="info-head">
        <div
          className="info-head__art inspector__art"
          tabIndex={0}
          role="group"
          aria-label="Cover. Paste an image or an image link to replace it."
          onPaste={async (e) => {
            const item = [...e.clipboardData.items].find((i) => i.type.startsWith("image/"));
            if (item) {
              e.preventDefault();
              const file = item.getAsFile();
              if (file) onArtData(t.id, new Uint8Array(await file.arrayBuffer()));
              return;
            }
            const text = e.clipboardData.getData("text").trim();
            if (/^https?:\/\//.test(text)) {
              e.preventDefault();
              onArtUrl(t.id, text);
            }
          }}
        >
          <CoverArt art={art} label={t.proposedArt ? "New cover" : "Cover"} />
          <div className="info-head__actions">
            <button
              type="button"
              className={t.favorite ? "info-head__action info-head__action--favorite" : "info-head__action"}
              onClick={() => onFavorite([t.id], !t.favorite)}
              aria-pressed={t.favorite}
              aria-label="Favourite"
              title={t.favorite ? "Favourite: five stars and in “Favourites” on Pioneer and Engine DJ players. Click to remove." : "Mark as Favourite"}
            >
              <Icon name={t.favorite ? "heartFill" : "heart"} small />
            </button>
            <button type="button" className="info-head__action" onClick={() => onChooseArt(t.id)} aria-label="Choose a cover" title="Choose a cover…">
              <Icon name="image" small />
            </button>
            {art && (
              <button type="button" className="info-head__action" onClick={() => onClearArt(t.id)} aria-label={t.proposedArt ? "Undo cover" : "Remove cover"} title={t.proposedArt ? "Undo cover" : "Remove cover"}>
                <Icon name={t.proposedArt ? "undo" : "trash"} small />
              </button>
            )}
            <button
              type="button"
              className="info-head__action"
              onClick={() => (pl.track?.id === t.id ? player.toggle() : player.play(t))}
              aria-label={`${playing ? "Pause" : "Play"} ${t.proposed.title || t.fileName}`}
              title={playing ? "Pause" : "Play"}
            >
              <Icon name={playing ? "pause" : "play"} small />
            </button>
          </div>
        </div>
        <div className="info-head__text">
          <strong>{draft.title || t.fileName}</strong>
          <span>{draft.artist || "Unknown artist"}</span>
          <span className="info-head__meta">
            {[formatDuration(t.info.duration), (t.info.format || "").toUpperCase(), t.proposedArt ? `new cover · ${t.proposedArt.width} px` : !art ? "no cover · paste one" : null].filter(Boolean).join(" · ")}
          </span>
        </div>
      </header>

      <FieldGroup
        title="Track"
        actions={
          changed.size > 0 || t.proposedArt || cuesChanged(t) ? (
            <Button variant="plain" onClick={() => onRevert(t.id)} title="Back to the tags in the file">
              Revert
            </Button>
          ) : undefined
        }
      >
        <FormRows>
          {text("title", "Title")}
          {text("artist", "Artist")}
          {text("remixer", "Remixer")}
        </FormRows>
      </FieldGroup>
      {on("album") && (
      <FieldGroup title="Album">
        <FormRows>
          {text("album", "Album")}
          {text("albumArtist", "Album Artist")}
          {num("trackNumber", "Track")}
          {num("discNumber", "Disc")}
          {num("year", "Year")}
        </FormRows>
      </FieldGroup>
      )}
      {on("sound") && (
      <FieldGroup title="Sound">
        <FormRows>
          {text("genre", "Genre")}
          {num("bpm", "BPM", 0.01)}
          <FormRow label="Key" was={was("key")}>
            <Popup
              label="Key"
              value={draft.key}
              options={keys}
              onChange={(v) => {
                const next = { ...draft, key: v };
                setDraft(next);
                commit(next);
              }}
            />
          </FormRow>
          {text("label", "Label")}
        </FormRows>
      </FieldGroup>
      )}
      {on("cues") && <HotCues t={t} onCues={onCues} onSuggest={onSuggestCues} />}
      {on("more") && (
      <FieldGroup title="More">
        <FormRows>
          {text("comment", "Comment")}
          {text("isrc", "ISRC")}
        </FormRows>
      </FieldGroup>
      )}

      {on("matches") && t.candidates.length > 0 && (
        <FieldGroup title="Matches">
          <FormRows>
            {t.candidates.slice(0, 5).map((c, i) => (
              <CandidateRow key={`${c.source}-${i}`} c={c} busy={busy} onUse={(withArt) => onCandidate(t.id, i, withArt)} />
            ))}
          </FormRows>
        </FieldGroup>
      )}

      <SoundcloudLink key={t.id} t={t} busy={busy} onLookUp={(url) => onSoundcloud(t.id, url)} />

      {on("analysis") && a && (
        <FieldGroup title="Analysis">
          <FormRows>
            <FormRow label="Tempo" readOnly>
              <span className="form-row__text">
                {a.bpm.toFixed(2)} BPM {a.beatConfidence < 0.4 && (
                  <span title="The beat was hard to follow, for example through a long breakdown or loose drums. The tempo may be off, often by half or double.">
                    <Badge tone="orange">Check by ear</Badge>
                  </span>
                )}
              </span>
            </FormRow>
            <FormRow label="Key" readOnly>
              <span className="form-row__text">
                {keyLabel(a.key, notation)} {a.keyConfidence < 0.4 && (
                  <span title={`Another key fitted almost as well, usually ${relative(a.key)}, which has the same notes. Check it by ear before mixing in key.`}>
                    <Badge tone="orange">Check by ear</Badge>
                  </span>
                )}
              </span>
            </FormRow>
            <FormRow label="First Beat" readOnly>
              <span className="form-row__text">{a.gridStart.toFixed(3)} s</span>
            </FormRow>
            <FormRow label="Energy" readOnly>
              <span className="form-row__text">{a.energy} of 10</span>
            </FormRow>
          </FormRows>
        </FieldGroup>
      )}

      {on("loudness") && a?.lufs != null && (
        <FieldGroup title="Loudness">
          <LoudnessMeter lufs={a.lufs} peakDb={a.peakDb} median={loudnessMedian} />
        </FieldGroup>
      )}

      {on("quality") && (
      <FieldGroup title="Quality">
        <QualityCard view={qualityView(t)} busy={busy} onCheck={() => onCheck([t.id])} />
      </FieldGroup>
      )}

      {on("file") && (
      <FieldGroup title="File">
        {t.error && <p className="notice notice--red">{t.error}</p>}
        {t.fixExtension && (
          <p className="notice notice--orange">
            This file is really {t.fixExtension.toUpperCase()}, not what its name says. Players may refuse it; applying renames it to .{t.fixExtension}.
          </p>
        )}
        {t.convertTo && <p className="notice notice--blue">Will be converted to {t.convertTo}.</p>}
        <FormRows>
          <FormRow label="Format" readOnly>
            <span className="form-row__text">
              {(t.info.format || "?").toUpperCase()} · {t.info.lossless ? `${t.info.bitDepth}-bit` : `${t.info.bitrate} kbps`} · {t.info.sampleRate / 1000} kHz
            </span>
          </FormRow>
          <FormRow label="Length" readOnly>
            <span className="form-row__text">{formatDuration(t.info.duration)}</span>
          </FormRow>
          <FormRow label="Size" readOnly>
            <span className="form-row__text">{(t.info.size / 1048576).toFixed(1)} MB</span>
          </FormRow>
          <FormRow label="Where" readOnly>
            <span className="form-row__text form-row__path" title={t.stickPath}>
              {"\u200E" + t.stickPath}
            </span>
            <button type="button" className="form-row__reveal" onClick={() => onReveal(t.path)} aria-label="Show in Finder" title="Show in Finder">
              <Icon name="chevron" small />
            </button>
          </FormRow>
        </FormRows>
      </FieldGroup>
      )}
      <FieldGroup>
        <FormRows>
          <FormRow label="Leave Out When Applying" readOnly>
            <Switch checked={t.skip} onChange={(skip) => onSave(t, draft, skip)} label="Leave out when applying" />
          </FormRow>
        </FormRows>
        <FormNote>When applying, this file and its library entry stay as they are.</FormNote>
      </FieldGroup>
    </div>
  );
}

const BULK: [keyof Tags, string][] = [
  ["artist", "Artist"],
  ["albumArtist", "Album Artist"],
  ["album", "Album"],
  ["genre", "Genre"],
  ["label", "Label"],
  ["year", "Year"],
];

function Many({ tracks, onBulk }: { tracks: TrackItem[]; onBulk: Props["onBulk"] }) {
  const ids = tracks.map((t) => t.id);
  const common = (k: keyof Tags) => {
    const vals = new Set(tracks.map((t) => show(t.proposed[k])));
    return vals.size === 1 ? [...vals][0] : null;
  };
  const [draft, setDraft] = useState<Record<string, string>>({});
  useEffect(() => setDraft({}), [ids.join("|")]);
  const skipped = tracks.filter((t) => t.skip).length;
  return (
    <div className="inspector__content">
      <header className="info-head">
        <div className="info-head__text">
          <strong>{tracks.length} Tracks</strong>
          <span className="info-head__meta">Type in a field to set it for all of them.</span>
        </div>
      </header>
      <FieldGroup title="Shared Details">
        <FormRows>
          {BULK.map(([k, label]) => {
            const c = common(k);
            return (
              <FormRow key={k} label={label}>
                <TextField
                  className="form-row__input"
                  placeholder={c === null ? "Mixed" : "—"}
                  value={draft[k] ?? c ?? ""}
                  onChange={(e) => setDraft({ ...draft, [k]: e.target.value })}
                  onBlur={() => {
                    if (draft[k] === undefined) return;
                    const raw = draft[k];
                    onBulk(ids, k, k === "year" ? (raw ? parseInt(raw, 10) || null : null) : raw);
                  }}
                  onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
                />
              </FormRow>
            );
          })}
        </FormRows>
      </FieldGroup>
      <FieldGroup>
        <FormRows>
          <FormRow label="Leave Out When Applying" readOnly>
            <Switch checked={skipped === tracks.length} onChange={(v) => onBulk(ids, "skip", v)} label="Leave out when applying" />
          </FormRow>
        </FormRows>
        {skipped > 0 && skipped < tracks.length && <FormNote>{skipped} of them are left out now.</FormNote>}
      </FieldGroup>
    </div>
  );
}

const SOURCE: Record<string, string> = { deezer: "Deezer", itunes: "Apple Music", spotify: "Spotify", soundcloud: "SoundCloud" };
const NUMERIC = new Set(["trackNumber", "discNumber", "year", "bpm"]);

/** A typed value as the tag wants it: numbers parsed (comma or point), empty as null. */
function parseField(k: string, raw: string): unknown {
  if (!NUMERIC.has(k)) return raw;
  const t = raw.replace(",", ".").trim();
  if (t === "") return null;
  const v = k === "bpm" ? parseFloat(t) : parseInt(t, 10);
  return Number.isNaN(v) ? null : v;
}

/** What the native inspector shows, worded here so the Swift side only lays it out. */
function nativeView(tracks: TrackItem[], notation: Settings["keyNotation"], loadedId: string | null, checking: string | null, playing = false, loudnessMedian: number | null = null, wave = "") {
  const keys = [{ value: "", label: "None" }, ...CAMELOT.map((c) => ({ value: c, label: notation === "musical" ? `${keyLabel(c, notation)} (${c})` : `${c} (${keyLabel(c, "musical")})` }))];
  if (tracks.length === 1) {
    const t = tracks[0];
    const changed = new Set(changedFields(t));
    const fields: Record<string, string> = {};
    const was: Record<string, string> = {};
    for (const k of Object.keys(t.proposed) as (keyof Tags)[]) {
      fields[k] = show(t.proposed[k]);
      if (changed.has(k)) was[k] = k === "key" && t.current.key ? keyLabel(t.current.key, notation) : show(t.current[k]);
    }
    const art = t.proposedArt ?? t.currentArt;
    const a = t.analysis;
    const analysis = a
      ? [
          { label: "Tempo", value: `${a.bpm.toFixed(2)} BPM`, check: a.beatConfidence < 0.4 ? "The beat was hard to follow, for example through a long breakdown or loose drums. The tempo may be off, often by half or double." : undefined },
          { label: "Key", value: keyLabel(a.key, notation), check: a.keyConfidence < 0.4 ? `Another key fitted almost as well, usually ${relative(a.key)}, which has the same notes. Check it by ear before mixing in key.` : undefined },
          { label: "First Beat", value: `${a.gridStart.toFixed(3)} s` },
          { label: "Energy", value: `${a.energy} of 10` },
        ]
      : [];
    const notices = [
      ...(t.error ? [{ tone: "red", text: t.error }] : []),
      ...(t.fixExtension ? [{ tone: "orange", text: `This file is really ${t.fixExtension.toUpperCase()}, not what its name says. Players may refuse it; applying renames it to .${t.fixExtension}.` }] : []),
      ...(t.convertTo ? [{ tone: "blue", text: `Will be converted to ${t.convertTo}.` }] : []),
    ];
    return {
      keys,
      one: {
        id: t.id,
        title: t.proposed.title || t.fileName,
        artist: t.proposed.artist || "Unknown Artist",
        meta: [formatDuration(t.info.duration), (t.info.format || "").toUpperCase(), t.proposedArt ? `new cover · ${t.proposedArt.width} px` : !art ? "no cover" : null].filter(Boolean).join(" · "),
        path: t.path,
        stickPath: t.stickPath,
        art: art?.path ?? null,
        artNew: !!t.proposedArt,
        fields,
        was,
        canRevert: changed.size > 0 || !!t.proposedArt || cuesChanged(t),
        cues: hotCues.list(t).map((c) => ({ slot: c.slot, letter: HOT_CUE_LETTERS[c.slot - 1], time: formatCue(c.ms), comment: c.comment, ms: c.ms })),
        durationMs: (t.analysis?.duration || t.info.duration) * 1000,
        wave: wave || null,
        cueLoaded: loadedId === t.id,
        playing: loadedId === t.id && playing,
        cueChecking: loadedId === t.id ? checking : null,
        cueFree: hotCues.freeSlot(t) !== null,
        candidates: t.candidates.slice(0, 5).map((c, index) => ({
          index,
          title: `${c.tags.artist} – ${c.tags.title}`,
          detail: [c.tags.album, c.tags.year, c.tags.genre].filter(Boolean).join(" · "),
          source: SOURCE[c.source] ?? c.source,
          pct: Math.round(c.score * 100),
          art: c.artworkUrl,
        })),
        analysis,
        notices,
        file: [
          { label: "Format", value: `${(t.info.format || "?").toUpperCase()} · ${t.info.lossless ? `${t.info.bitDepth}-bit` : `${t.info.bitrate} kbps`} · ${t.info.sampleRate / 1000} kHz` },
          { label: "Length", value: formatDuration(t.info.duration) },
          { label: "Size", value: `${(t.info.size / 1048576).toFixed(1)} MB` },
        ],
        skip: t.skip,
        favorite: t.favorite,
        loudness: a?.lufs != null ? { lufs: a.lufs, peak: a.peakDb ?? null, median: loudnessMedian } : null,
        quality: qualityIssues(t).map((q) => q.text),
        qualityView: qualityView(t),
        qualityChecked: qualityChecked(t),
      },
    };
  }
  if (tracks.length > 1) {
    const common: Record<string, string> = {};
    const mixed: string[] = [];
    for (const [k] of BULK) {
      const vals = new Set(tracks.map((t) => show(t.proposed[k])));
      if (vals.size === 1) common[k] = [...vals][0];
      else mixed.push(k);
    }
    return { keys, many: { ids: tracks.map((t) => t.id), common, mixed, skipped: tracks.filter((t) => t.skip).length } };
  }
  return { keys };
}

type NativeEvent = { op: string; id?: string; ids?: string[]; field?: string; value?: unknown; index?: number; withArt?: boolean; data?: string; url?: string; slot?: number };

/** macOS: an empty column in the page, with the SwiftUI inspector laid over it. */
function NativeInspector(p: Props & { covered?: boolean; shown?: boolean }) {
  const ref = useRef<HTMLElement>(null);
  const [rect, setRect] = useState<{ x: number; y: number; width: number; height: number } | null>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      const r = el.getBoundingClientRect();
      setRect({ x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) });
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    window.addEventListener("resize", measure);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", measure);
      api.nativeInspector({ visible: false }).catch(() => {});
    };
  }, []);
  // The column slides without changing size, which ResizeObserver doesn't see: measure every frame meanwhile.
  const [sliding, setSliding] = useState(false);
  const firstShown = useRef(true);
  useEffect(() => {
    if (firstShown.current) {
      firstShown.current = false;
      return;
    }
    const el = ref.current;
    if (!el) return;
    setSliding(true);
    let frame = 0;
    const end = performance.now() + 600;
    const tick = () => {
      const r = el.getBoundingClientRect();
      setRect({ x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) });
      if (performance.now() < end) frame = requestAnimationFrame(tick);
      else setSliding(false);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [p.shown]);
  const pl = usePlayer();
  const loadedId = pl.track?.id ?? null;
  const checking = pl.checking ? `${pl.checking.at} of ${pl.checking.of}` : null;
  const wave = useWaveform(p.tracks.length === 1 ? p.tracks[0] : null);
  const view = useMemo(() => nativeView(p.tracks, p.notation, loadedId, checking, pl.playing, p.loudnessMedian, wave), [p.tracks, p.notation, loadedId, checking, pl.playing, p.loudnessMedian, wave]);
  const visible = !p.covered && (p.shown !== false || sliding);
  useEffect(() => {
    if (rect) api.nativeInspector({ visible, frame: rect, busy: p.busy, hidden: p.hidden ?? [], ...view }).catch(() => {});
  }, [rect, view, p.busy, visible, p.hidden]);

  const latest = useRef(p);
  latest.current = p;
  useEffect(() => {
    const un = listen<NativeEvent>("inspector", ({ payload: e }) => {
      const q = latest.current;
      const t = q.tracks.find((t) => t.id === e.id);
      switch (e.op) {
        case "edit":
          if (t && e.field) {
            const next = { ...t.proposed, [e.field]: parseField(e.field, String(e.value ?? "")) };
            if (JSON.stringify(next) !== JSON.stringify(t.proposed)) q.onSave(t, next, t.skip);
          }
          break;
        case "skip":
          if (t) q.onSave(t, t.proposed, !!e.value);
          break;
        case "bulk":
          if (e.ids && e.field) q.onBulk(e.ids, e.field as keyof Tags, parseField(e.field, String(e.value ?? "")));
          break;
        case "bulkSkip":
          if (e.ids) q.onBulk(e.ids, "skip", !!e.value);
          break;
        case "revert":
          if (e.id) q.onRevert(e.id);
          break;
        case "candidate":
          if (e.id && e.index !== undefined) q.onCandidate(e.id, e.index, !!e.withArt);
          break;
        case "chooseArt":
          if (e.id) q.onChooseArt(e.id);
          break;
        case "clearArt":
          if (e.id) q.onClearArt(e.id);
          break;
        case "favorite":
          if (e.ids ?? e.id) q.onFavorite(e.ids ?? [e.id!], !!e.value);
          break;
        case "check":
          if (e.id) q.onCheck([e.id]);
          break;
        case "artData":
          if (e.id && e.data) q.onArtData(e.id, Uint8Array.from(atob(e.data), (c) => c.charCodeAt(0)));
          break;
        case "artUrl":
          if (e.id && e.url) q.onArtUrl(e.id, e.url);
          break;
        case "soundcloud":
          if (e.id && e.url) q.onSoundcloud(e.id, e.url);
          break;
        case "play":
          // The button pauses and resumes the track it belongs to; another track starts fresh.
          if (t && player.loadedId() === t.id) player.toggle();
          else if (t) player.play(t);
          break;
        case "reveal":
          if (t) q.onReveal(t.path);
          break;
        case "addCue": {
          const next = t && hotCues.set(t);
          if (t && next) q.onCues(t.id, next);
          break;
        }
        case "setCue": {
          const next = t && e.slot && hotCues.set(t, e.slot);
          if (t && next) q.onCues(t.id, next);
          break;
        }
        case "clearCue":
          if (t && e.slot) q.onCues(t.id, hotCues.clear(t, e.slot));
          break;
        case "suggestCues":
          if (t) q.onSuggestCues(t.id);
          break;
        case "quickCheck":
          if (t) e.value === "stop" ? player.stopQuickCheck() : hotCues.check(t);
          break;
        case "jumpCue":
          if (t && e.slot) hotCues.jump(t, e.slot);
          break;
        case "seek":
          if (t && typeof e.value === "number") player.playFrom(t, e.value * (t.analysis?.duration || t.info.duration));
          break;
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, []);
  return <aside ref={ref} className="inspector inspector--native" aria-label="Track details" />;
}

export function Inspector(p: Props & { native?: boolean; covered?: boolean; shown?: boolean }) {
  if (p.native) return <NativeInspector {...p} />;
  if (p.tracks.length === 0) {
    return (
      <aside className="inspector inspector--empty" inert={p.shown === false}>
        <p className="inspector__none">No Selection</p>
      </aside>
    );
  }
  return (
    <aside className="inspector" aria-label="Track details" inert={p.shown === false}>
      {p.tracks.length === 1 ? <Single key={p.tracks[0].id} t={p.tracks[0]} {...p} /> : <Many tracks={p.tracks} onBulk={p.onBulk} />}
    </aside>
  );
}

/** The track's quality at a glance: a grade, where its format sits, how far the highs reach,
 *  a checklist, then the advice for anything found. */
function QualityCard({ view: v, busy, onCheck }: { view: QualityView; busy?: boolean; onCheck: () => void }) {
  const mark = { ok: "check", warn: "alert", bad: "close", unknown: "help" } as const;
  return (
    <div className="qcard">
      <div className="qcard__head">
        <span className={`qcard__badge qcard__badge--${v.tone}`}>
          <Icon name={v.tone === "green" ? "seal" : "alert"} />
        </span>
        <span className="qcard__title">
          <strong>{v.grade}</strong>
          <span>{v.format}</span>
        </span>
      </div>
      <div className="qcard__tiers" role="img" aria-label={`Sound quality: ${QUALITY_TIERS[v.tier]}`}>
        {QUALITY_TIERS.map((x, i) => (
          <span key={x} className={i === v.tier ? `qcard__tier qcard__tier--on qcard__tier--${i}` : i < v.tier ? `qcard__tier qcard__tier--below qcard__tier--${i}` : "qcard__tier"}>
            {x}
          </span>
        ))}
      </div>
      {v.range && (
        <div className="qcard__range">
          <span className="qcard__range-bar">
            <span className={`qcard__range-fill qcard__range-fill--${v.range.tone}`} style={{ width: `${v.range.fraction * 100}%` }} />
          </span>
          <span className="qcard__range-text">{v.range.text}</span>
        </div>
      )}
      <ul className="qcard__checks">
        {v.checks.map((c) => (
          <li key={c.label} className={`qcard__check qcard__check--${c.state}`}>
            <Icon name={mark[c.state]} small />
            {c.label}
          </li>
        ))}
      </ul>
      {v.advice.map((a) => (
        <p key={a.text} className={a.serious ? "notice notice--red" : "notice notice--orange"}>
          {a.text}
        </p>
      ))}
      {!v.checked && (
        <Button disabled={busy} onClick={onCheck}>
          Check Audio
        </Button>
      )}
    </div>
  );
}
