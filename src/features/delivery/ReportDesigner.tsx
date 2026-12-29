import { createContext, useContext, useEffect, useEffectEvent, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";

import {
  getReportPreview,
  type FigureFormat,
  type ReportDesign,
  type ReportMetric,
  type ReportPalette,
  type ReportPaletteColors,
  type ReportPoint,
  type ReportPreview,
  type ReportRequest,
  type ReportTemplate,
  type ReportVisual,
} from "../../bridge";
import { errorMessage } from "../../bridge/errors";
import { DataChecks } from "../../components/DataChecks";
import { Icon } from "../../components/Icon";
import { ModalDialog } from "../../components/ModalDialog";
import {
  axisTicks,
  chartFigure,
  cleanTitle,
  intensity,
  linePoints,
  lineSummary,
  metricLabel,
  pointLabel,
  reportNumber,
  secondLine,
  shares,
  spreadIndexes,
  MAX_REPORT_TITLE,
  PALETTE_LABELS,
  REPORT_TEMPLATES,
} from "./reportModel";
import "./report-designer.css";

/** The region Power BI writes figures with, as the engine reads it. */
const ReportLocale = createContext("es-ES");

interface ReportDesignerProps {
  /** The design already chosen, to start from it. */
  design: ReportDesign | null;
  /** What Gráficos was showing, to start from it while there is no design. */
  seed?: Omit<ReportRequest, "template"> | null;
  onUse: (design: ReportDesign) => void;
  onClose: () => void;
}

/** Charts of categories each page holds. */
const CATEGORY_SLOTS: Record<ReportTemplate, number> = { summary: 4, evolution: 1, categories: 2, detail: 2 };
/** Each list has its own name: four equal ones could not be told apart. */
const CATEGORY_LABELS = ["Comparar por", "Y también por", "Tercera columna", "Cuarta columna"];
/** Below this width a card gives more room to the names of its bars. */
const NARROW_CARD = 500;
/** Below this height the key of a ring goes beside it. */
const LOW_CARD = 280;
/** Columns the page leaves out that are named before counting the rest. */
const NAMED_COLUMNS = 6;
/** Above this height a filter shows its values; below, it is a drop-down list. */
const SLICER_LIST_HEIGHT = 120;
/** Few columns carry their own figure; more than these need the scale instead. */
const LABELLED_COLUMNS = 8;

function initialRequest(design: ReportDesign | null, seed: ReportDesignerProps["seed"]): ReportRequest {
  if (!design) return { ...seed, template: "summary" };
  return {
    template: design.template,
    metric: design.metric,
    ...(design.date === null ? {} : { date: design.date }),
    categories: design.categories,
  };
}

/** Full-screen design of the Power BI page: a template, its columns and the live preview. */
export function ReportDesigner({ design, seed = null, onUse, onClose }: ReportDesignerProps) {
  const [request, setRequest] = useState(() => initialRequest(design, seed));
  const [preview, setPreview] = useState<ReportPreview | null>(null);
  // Neither changes a figure, so they are put on the page without asking again.
  const [palette, setPalette] = useState<ReportPalette>(design?.palette ?? "green");
  const [title, setTitle] = useState(design?.title ?? null);
  /** The visual being changed on the page. */
  const [editing, setEditing] = useState<string | null>(null);
  const stageRef = useRef<HTMLElement>(null);
  const [status, setStatus] = useState<{ kind: "loading" } | { kind: "ready" } | { kind: "error"; message: string }>({
    kind: "loading",
  });

  const load = useEffectEvent((asked: ReportRequest, isCurrent: () => boolean) => {
    setStatus({ kind: "loading" });
    getReportPreview(asked).then(
      (next) => {
        if (!isCurrent()) return;
        setPreview(next);
        // The page changed so much that the visual no longer offers a change.
        const edited = next.visuals.find((visual) => visual.id === editing);
        if (editing !== null && !(edited && editable(edited, next))) closeEditor(null);
        setStatus({ kind: "ready" });
      },
      (error: unknown) => {
        if (isCurrent()) setStatus({ kind: "error", message: errorMessage(error) });
      },
    );
  });
  useEffect(() => {
    let current = true;
    load(request, () => current);
    return () => {
      current = false;
    };
  }, [request]);

  const metrics: ReportMetric[] = [
    { kind: "rows" },
    ...(preview?.options.measures ?? []).flatMap((column): ReportMetric[] => [
      { kind: "sum", column },
      { kind: "average", column },
    ]),
  ];
  // What was asked for, not what the page kept: a page with fewer charts, or a
  // second change made while the first loads, must not lose the rest.
  const chosen = request.categories ?? preview?.design.categories ?? [];
  // As text, Power BI can neither add a column up nor place it in time.
  const textColumns = [...(preview?.options.textDates ?? []), ...(preview?.options.textNumbers ?? [])];
  const usesMetric = request.template !== "detail";
  const usesDate = request.template === "summary" || request.template === "evolution";
  const categorySlots = CATEGORY_SLOTS[request.template];
  const categories = chosen.slice(0, categorySlots);
  const leftOut = preview?.leftOut ?? [];
  const edited = preview?.visuals.find((visual) => visual.id === editing);
  const colors = preview?.options.palettes.find((option) => option.id === palette);
  const canUse = status.kind === "ready" && preview !== null && preview.unavailable === null;

  /** Focus goes back to the visual, or to the page when that visual is gone. */
  function closeEditor(visual: string | null) {
    setEditing(null);
    const button = visual === null ? null : document.getElementById(`edit-${visual}`);
    (button ?? stageRef.current)?.focus();
  }

  function chooseCategory(slot: number, column: string) {
    const next = column === ""
      // Without this the first hidden column would take the place just emptied.
      ? categories.filter((_column, index) => index !== slot)
      : [...chosen.slice(0, slot), column, ...chosen.slice(slot + 1).filter((other) => other !== column)];
    setRequest({ ...request, categories: next });
  }

  return (
    <ModalDialog role="dialog" variant="fullscreen" labelledBy="report-designer-title" describedBy="report-designer-intro" onDismiss={onClose}>
      <div className="report-designer">
        <header className="report-designer__header">
          <div>
            <h2 id="report-designer-title">Diseñar el informe</h2>
            <p id="report-designer-intro">Pulsa el título o un gráfico para cambiarlo.</p>
          </div>
          {preview && (
            <fieldset className="report-designer__palettes">
              <legend>Color</legend>
              {preview.options.palettes.map((option) => (
                <label key={option.id} title={PALETTE_LABELS[option.id]}>
                  <input
                    type="radio"
                    name="report-palette"
                    className="visually-hidden"
                    checked={palette === option.id}
                    onChange={() => setPalette(option.id)}
                  />
                  <span className="report-designer__swatch" style={{ background: option.high }}>
                    {palette === option.id && <Icon name="check" size={16} />}
                  </span>
                  <span className="visually-hidden">{PALETTE_LABELS[option.id]}</span>
                </label>
              ))}
            </fieldset>
          )}
          <button type="button" className="secondary-action" onClick={onClose}>Cerrar</button>
        </header>
        <form className="report-designer__controls" onSubmit={(event) => event.preventDefault()}>
          <fieldset className="report-designer__templates">
            <legend>Variante</legend>
            {REPORT_TEMPLATES.map((template) => (
              <label key={template.id}>
                <TemplateThumbnail template={template.id} />
                <input
                  type="radio"
                  name="report-template"
                  checked={request.template === template.id}
                  onChange={() => setRequest({ ...request, template: template.id })}
                />
                <strong>{template.label}</strong>
                {/* The drawing says it to whoever sees it. */}
                <span className="visually-hidden">{template.description}</span>
              </label>
            ))}
          </fieldset>
          {preview && usesMetric && (
            <label className="report-designer__field report-designer__field--wide">
              Qué medir
              <MetricSelect metrics={metrics} value={preview.design.metric} onChange={(metric) => setRequest({ ...request, metric })} />
            </label>
          )}
          {preview && usesDate && preview.options.dates.length > 0 && (
            <label className="report-designer__field">
              Fecha
              <select
                value={preview.design.date ?? ""}
                onChange={(event) => setRequest({ ...request, date: event.target.value })}
              >
                {preview.options.dates.map((column) => <option key={column} value={column}>{column}</option>)}
              </select>
            </label>
          )}
          {preview && Array.from({ length: Math.min(categorySlots, categories.length + 1) }, (_, slot) => {
            const others = categories.filter((_column, index) => index !== slot);
            const offered = preview.options.categories.filter((column) => !others.includes(column));
            if (offered.length === 0) return null;
            const filters = request.template === "detail";
            return (
              <label key={slot} className="report-designer__field">
                {slot === 0 && filters ? "Filtrar por" : CATEGORY_LABELS[slot]}
                <select value={categories[slot] ?? ""} title={categories[slot]} onChange={(event) => chooseCategory(slot, event.target.value)}>
                  <option value="">Ninguna</option>
                  {offered.map((column) => <option key={column} value={column}>{column}</option>)}
                </select>
              </label>
            );
          })}
        </form>
        <section ref={stageRef} className="report-designer__stage" aria-labelledby="report-preview-title" aria-busy={status.kind === "loading"} tabIndex={0}>
          <h3 id="report-preview-title" className="visually-hidden">Vista previa</h3>
          <p className="visually-hidden" role="status">
            {status.kind === "loading" ? "Calculando la vista previa…" : status.kind === "ready" ? "Vista previa lista." : ""}
          </p>
          {status.kind === "error" && (
            <div className="notice notice--error" role="alert">
              <p>{status.message}</p>
              <button type="button" className="secondary-action" onClick={() => setRequest({ ...request })}>Reintentar</button>
            </div>
          )}
          {status.kind !== "error" && !preview && <div className="report-designer__blank"><p>Calculando la vista previa…</p></div>}
          {status.kind !== "error" && preview?.unavailable && (
            <div className="report-designer__blank"><p>{preview.unavailable}</p></div>
          )}
          {status.kind !== "error" && preview && preview.visuals.length > 0 && (
            <ReportLocale value={preview.locale}>
              <div className="report-desk">
                <div className="report-page" style={colors && pageColors(colors)}>
                  <div className="report-page__canvas" style={{ aspectRatio: `${preview.width} / ${preview.height}` }}>
                    {preview.visuals.map((visual) => (
                      <Visual
                        // Another kind is another card: a reused one kept the white
                        // text of the main figure on its white chart.
                        key={`${visual.id}-${visual.content.kind}`}
                        visual={visual.content.kind === "header" && title !== null ? { ...visual, title } : visual}
                        pageWidth={preview.width}
                        pageHeight={preview.height}
                        expanded={visual.id === editing}
                        onEdit={editable(visual, preview) ? () => setEditing(visual.id === editing ? null : visual.id) : undefined}
                      />
                    ))}
                  </div>
                </div>
                {edited && editable(edited, preview) && (
                  <VisualEditor
                    key={edited.id}
                    visual={edited}
                    preview={preview}
                    metrics={metrics}
                    title={title}
                    taken={categories.filter((column) => column !== edited.column)}
                    onTitle={setTitle}
                    onMetric={(metric) => setRequest({ ...request, metric })}
                    onDate={(date) => setRequest({ ...request, date })}
                    onCategory={(column) => chooseCategory(categories.indexOf(edited.column ?? ""), column)}
                    // «Comparar categorías» is nothing without its last one.
                    onRemove={request.template === "categories" && categories.length < 2 ? undefined : () => {
                      closeEditor(null);
                      chooseCategory(categories.indexOf(edited.column ?? ""), "");
                    }}
                    onClose={(refocus) => refocus ? closeEditor(edited.id) : setEditing(null)}
                  />
                )}
              </div>
            </ReportLocale>
          )}
          {status.kind !== "error" && preview?.unavailable === null && <div className="report-designer__checks"><DataChecks checks={preview.checks} open /></div>}
          {status.kind !== "error" && leftOut.length > 0 && (
            <p className="report-designer__note">
              {leftOut.length === 1 ? "No sale" : "No salen"} en la página: {leftOut.slice(0, NAMED_COLUMNS).join(", ")}
              {leftOut.length > NAMED_COLUMNS && ` y ${leftOut.length - NAMED_COLUMNS} más`}.
              {leftOut.length === 1 ? " La tienes" : " Las tienes"} en los datos de Power BI.
            </p>
          )}
          {status.kind !== "error" && textColumns.length > 0 && (
            <p className="report-designer__note">
              {textColumns.length === 1
                ? `${textColumns[0]} está guardada como texto. Para usarla`
                : `${textColumns.slice(0, -1).join(", ")} y ${textColumns.at(-1)} están guardadas como texto. Para usarlas`}
              {" "}como fecha o número, cambia su tipo en Limpiar.
            </p>
          )}
        </section>
        <footer className="report-designer__footer">
          <p>Power BI carga los datos al abrir el informe. Guárdalo allí para conservarlo.</p>
          <button
            type="button"
            className="primary-action"
            aria-disabled={!canUse || undefined}
            onClick={() => {
              if (canUse) onUse({ ...preview.design, title, palette });
            }}
          >
            Usar este diseño
          </button>
        </footer>
      </div>
    </ModalDialog>
  );
}

/** Boxes of each page in a 64 by 36 drawing: x, y, width, height and whether it holds the data. */
const THUMBNAILS: Record<ReportTemplate, ReadonlyArray<readonly [number, number, number, number, boolean?]>> = {
  summary: [
    [4, 8, 12, 5], [18.7, 8, 12, 5], [33.3, 8, 12, 5], [48, 8, 12, 5],
    [43, 16, 14, 2, true], [43, 19.5, 9, 2, true], [4, 25, 16, 2, true], [4, 28.5, 11, 2, true], [4, 32, 6, 2, true],
    [32, 30, 3, 4, true], [37, 27, 3, 7, true], [42, 25, 3, 9, true], [47, 28, 3, 6, true], [52, 26, 3, 8, true],
  ],
  evolution: [[4, 28, 5, 5, true], [11, 26, 5, 7, true], [18, 24, 5, 9, true], [36, 24, 24, 2, true], [36, 27.5, 16, 2, true], [36, 31, 9, 2, true]],
  categories: [
    [4, 8, 12, 11], [4, 22, 12, 11],
    [20, 8, 40, 2.6, true], [20, 12.2, 28, 2.6, true], [20, 16.4, 16, 2.6, true],
    [20, 22, 36, 2.6, true], [20, 26.2, 24, 2.6, true], [20, 30.4, 10, 2.6, true],
  ],
  detail: [[4, 8, 27, 4], [33, 8, 27, 4], [4, 15, 56, 3, true], [4, 20, 56, 2], [4, 24, 56, 2], [4, 28, 56, 2], [4, 32, 56, 2]],
};

/** The area over time of the pages that have one. */
const THUMBNAIL_AREAS: Partial<Record<ReportTemplate, string>> = {
  summary: "4,23 4,19 13,16 22,18 31,15 39,17 39,23",
  evolution: "4,21 4,15 18,9 32,14 46,8 60,12 60,21",
};

/** The page of a variant in miniature, so it is chosen by its shape. */
function TemplateThumbnail({ template }: { template: ReportTemplate }) {
  const area = THUMBNAIL_AREAS[template];
  return (
    <svg className="report-thumbnail" viewBox="0 0 64 36" preserveAspectRatio="none" aria-hidden="true">
      <rect data-band="" width="64" height="5" />
      {THUMBNAILS[template].map(([x, y, width, height, data]) => (
        <rect key={`${x} ${y}`} x={x} y={y} width={width} height={height} rx=".8" data-ink={data || undefined} />
      ))}
      {area && <polygon points={area} />}
    </svg>
  );
}

const ofPage = (value: number, total: number) => `${(value / total) * 100}%`;

/** Whether something can be chosen on the visual: a single date is no choice. */
function editable({ edits }: ReportVisual, { options }: ReportPreview): boolean {
  return edits.some((edit) => edit !== "date" || options.dates.length > 1);
}

function pageColors({ high, low, main, desk, edge, series }: ReportPaletteColors): CSSProperties {
  return {
    "--report-high": high,
    "--report-low": low,
    "--report-main": main,
    "--report-desk": desk,
    "--report-edge": edge,
    ...Object.fromEntries(series.map((color, index) => [`--series-${index + 1}`, color])),
  } as CSSProperties;
}

interface VisualEditorProps {
  visual: ReportVisual;
  preview: ReportPreview;
  metrics: ReportMetric[];
  title: string | null;
  /** Categories other visuals already show. */
  taken: string[];
  onTitle: (title: string | null) => void;
  onMetric: (metric: ReportMetric) => void;
  onDate: (date: string) => void;
  onCategory: (column: string) => void;
  onRemove: (() => void) | undefined;
  /** `refocus` when it was closed from the keyboard or its own button. */
  onClose: (refocus: boolean) => void;
}

/** The choices of one visual, beside it so the change is seen as it happens. */
function VisualEditor({ visual, preview, metrics, title, taken, onTitle, onMetric, onDate, onCategory, onRemove, onClose }: VisualEditorProps) {
  const ref = useRef<HTMLFormElement>(null);
  const [draft, setDraft] = useState(title ?? "");
  const { width, height, options, design } = preview;
  const edits = (edit: ReportVisual["edits"][number]) => visual.edits.includes(edit);

  const pointed = useEffectEvent((event: PointerEvent) => {
    const target = event.target as Element | null;
    // Its own visual closes it with the same press that opened it.
    if (ref.current?.contains(target) || target?.closest("[data-editable]")) return;
    onClose(false);
  });
  useEffect(() => {
    ref.current?.querySelector<HTMLElement>("input, select")?.focus();
    const listen = (event: PointerEvent) => pointed(event);
    document.addEventListener("pointerdown", listen);
    return () => document.removeEventListener("pointerdown", listen);
  }, []);

  function keyDown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    // Only this closes, not the whole dialog.
    event.preventDefault();
    event.stopPropagation();
    onClose(true);
  }

  const tall = visual.height > height * 0.6;
  const above = !tall && visual.y + visual.height / 2 > height / 2;
  const right = visual.x + visual.width / 2 > width / 2;
  const style: CSSProperties = {
    ...(right ? { right: ofPage(width - visual.x - visual.width, width) } : { left: ofPage(visual.x, width) }),
    ...(tall
      ? { bottom: ofPage(height - visual.y - visual.height, height) }
      : above ? { bottom: ofPage(height - visual.y, height) } : { top: ofPage(visual.y + visual.height, height) }),
  };
  return (
    <form
      ref={ref}
      className="report-editor"
      aria-label={`Cambiar «${visual.title}»`}
      style={style}
      onKeyDown={keyDown}
      onSubmit={(event) => {
        event.preventDefault();
        onClose(true);
      }}
    >
      {edits("title") && (
        <label>
          Título del informe
          <input
            type="text"
            value={draft}
            maxLength={MAX_REPORT_TITLE}
            placeholder={visual.title}
            onChange={(event) => {
              setDraft(event.target.value);
              onTitle(cleanTitle(event.target.value));
            }}
          />
        </label>
      )}
      {edits("category") && (
        <label>
          Columna
          <select value={visual.column ?? ""} onChange={(event) => onCategory(event.target.value)}>
            {options.categories.filter((column) => !taken.includes(column)).map((column) => <option key={column} value={column}>{column}</option>)}
          </select>
        </label>
      )}
      {edits("date") && options.dates.length > 1 && (
        <label>
          Columna de fecha
          <select value={design.date ?? ""} onChange={(event) => onDate(event.target.value)}>
            {options.dates.map((column) => <option key={column} value={column}>{column}</option>)}
          </select>
        </label>
      )}
      {edits("metric") && (
        <label>
          Medida de la página
          <MetricSelect metrics={metrics} value={design.metric} onChange={onMetric} />
        </label>
      )}
      <div className="report-editor__actions">
        {edits("category") && onRemove && <button type="button" className="secondary-action" onClick={onRemove}>Quitar</button>}
        <button type="submit" className="secondary-action">Listo</button>
      </div>
    </form>
  );
}

function MetricSelect({ metrics, value, onChange }: { metrics: ReportMetric[]; value: ReportMetric; onChange: (metric: ReportMetric) => void }) {
  return (
    <select value={JSON.stringify(value)} onChange={(event) => onChange(JSON.parse(event.target.value) as ReportMetric)}>
      {metrics.map((metric) => <option key={JSON.stringify(metric)} value={JSON.stringify(metric)}>{metricLabel(metric)}</option>)}
    </select>
  );
}

interface VisualProps {
  visual: ReportVisual;
  pageWidth: number;
  pageHeight: number;
  expanded: boolean;
  /** Absent when the visual has nothing to choose. */
  onEdit: (() => void) | undefined;
}

function Visual({ visual, pageWidth, pageHeight, expanded, onEdit }: VisualProps) {
  const locale = useContext(ReportLocale);
  // On a figure, how it changes says more than how it is calculated.
  const second = (visual.content.kind === "card" && visual.content.change) || secondLine(visual.subtitle, visual.notes, locale);
  const style = {
    "--left": ofPage(visual.x, pageWidth),
    "--top": ofPage(visual.y, pageHeight),
    "--width": ofPage(visual.width, pageWidth),
    "--height": ofPage(visual.height, pageHeight),
  } as CSSProperties;
  return (
    <figure
      className={`report-visual report-visual--${visual.content.kind}`}
      data-main={(visual.content.kind === "card" && visual.content.main) || undefined}
      data-narrow={visual.width < NARROW_CARD || undefined}
      data-low={visual.height < LOW_CARD || undefined}
      data-editable={onEdit ? "" : undefined}
      data-expanded={expanded || undefined}
      style={style}
      // The whole card answers to the pointer; the button inside, to the keyboard.
      onClick={onEdit}
    >
      <figcaption>
        <strong title={visual.title}>{visual.title}</strong>
        {second && <small title={second}>{second}</small>}
      </figcaption>
      <VisualContent visual={visual} />
      {onEdit && (
        <button type="button" id={`edit-${visual.id}`} className="report-visual__edit" aria-label={`Cambiar «${visual.title}»`} aria-expanded={expanded}>
          <Icon name="edit" size={14} />
        </button>
      )}
    </figure>
  );
}

function VisualContent({ visual }: { visual: ReportVisual }) {
  const locale = useContext(ReportLocale);
  const { content } = visual;
  switch (content.kind) {
    case "header":
      return null;
    case "card": {
      const figure = chartFigure(content.value, content.format, locale);
      return (
        <p className="report-card" style={{ "--length": figure.length } as CSSProperties}>{figure}</p>
      );
    }
    case "bars": {
      const values = content.items.map((item) => item.value);
      const largest = Math.max(...values.map(Math.abs), 0) || 1;
      // Room for the longest figure, so it never squeezes the bar it measures.
      const room = Math.max(0, ...values.map((value) => chartFigure(value, content.format, locale).length));
      if (values.length === 0) return <p className="report-visual__more">Sin datos</p>;
      return (
        <>
          <ul className="report-bars" data-even={content.even || undefined} style={{ "--room": `${room + 1}ch`, "--thick": `${content.items.length <= 3 ? 2.2 : content.items.length <= 5 ? 1.5 : 1.1}em` } as CSSProperties}>
            {content.items.map((item) => (
              <li key={item.label ?? "\0"}>
                <span className="report-bars__label" title={pointLabel(item.label, false)}>{pointLabel(item.label, false)}</span>
                <span className="report-bars__track">
                  <span
                    aria-hidden="true"
                    style={{
                      "--size": Math.abs(item.value) / largest,
                      "--level": `${intensity(item.value, content.lowest, values[0] ?? 0) * 100}%`,
                    } as CSSProperties}
                  />
                  <span className="report-bars__value">{chartFigure(item.value, content.format, locale)}</span>
                </span>
              </li>
            ))}
          </ul>
          {content.moreCount > 0 && <p className="report-visual__more">Y {reportNumber(content.moreCount)} más en Power BI</p>}
        </>
      );
    }
    case "breakdown":
      return (
        <>
          <table className="report-breakdown">
            <thead>
              <tr>
                {content.columns.map((column) => <th key={column} scope="col">{column}</th>)}
              </tr>
            </thead>
            <tbody>
              {content.rows.map((row) => (
                <tr key={row.label}>
                  <th scope="row" title={row.label}>{row.label}</th>
                  <td>
                    <span className="report-breakdown__share" style={{ "--size": row.share / (content.rows[0]?.share || 1) } as CSSProperties}>
                      {Math.round(row.share * 100)} %
                    </span>
                  </td>
                  {row.values.map((value, index) => (
                    <td key={content.columns[index + 2]}>{value === null ? "" : chartFigure(value, content.formats[index] ?? { unit: 1, decimals: 2 }, locale)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
          {content.moreCount > 0 && <p className="report-visual__more">Y {reportNumber(content.moreCount)} más en Power BI</p>}
        </>
      );
    case "share":
      return <ShareRing items={content.items} />;
    case "columns":
      return <PeriodColumns items={content.items} format={content.format} />;
    case "line":
      return <PeriodArea items={content.items} even={content.even} format={content.format} />;
    case "slicer":
      if (visual.height < SLICER_LIST_HEIGHT) return <p className="report-dropdown">Todas</p>;
      return (
        <>
          <ul className="report-slicer">
            {content.values.map((value) => <li key={value ?? "\0"}>{pointLabel(value, false)}</li>)}
          </ul>
          {content.moreCount > 0 && <p className="report-visual__more">Y {reportNumber(content.moreCount)} más en Power BI</p>}
        </>
      );
    case "table":
      return (
        <div className="report-table" role="region" aria-label="Primeras filas de la tabla" tabIndex={0}>
          <table>
            <thead><tr>{content.columns.map((column, index) => <th key={column} scope="col" className={content.numeric[index] ? "report-table__number" : undefined}>{column}</th>)}</tr></thead>
            <tbody>
              {content.rows.map((row, index) => (
                <tr key={index}>{row.map((cell, column) => <td key={content.columns[column]} className={content.numeric[column] ? "report-table__number" : undefined}>{cell}</td>)}</tr>
              ))}
            </tbody>
          </table>
        </div>
      );
  }
}

/** The frame of a chart over time: its scale, its grid and the periods below. */
function PeriodFrame({ items, format, ticks, children }: { items: ReportPoint[]; format: FigureFormat; ticks: number[]; children: ReactNode }) {
  const locale = useContext(ReportLocale);
  // The scale has round steps: decimals only where a step needs them.
  const step = ticks.length > 1 ? ticks[0]! - ticks[1]! : 0;
  const scale = format.unit === 1 && step >= 5 && Number.isInteger(step) ? { ...format, decimals: 0 } : format;
  return (
    <div className="report-plot" role="img" aria-label={lineSummary(items, locale)}>
      <span className="report-plot__scale">{ticks.map((tick) => <span key={tick}>{chartFigure(tick, scale, locale)}</span>)}</span>
      <div className="report-plot__area">
        <span className="report-plot__grid">{ticks.map((tick) => <i key={tick} data-zero={tick === 0 || undefined} />)}</span>
        {children}
      </div>
      <PeriodLabels items={items} />
    </div>
  );
}

function PeriodArea({ items, even, format }: { items: ReportPoint[]; even: boolean; format: FigureFormat }) {
  const locale = useContext(ReportLocale);
  const ticks = axisTicks(items);
  const points = linePoints(items, ticks);
  const line = points.map(({ x, y }) => `${x.toFixed(2)},${y.toFixed(2)}`).join(" ");
  const zero = linePoints([{ label: null, value: 0 }], ticks)[0]?.y ?? 100;
  const width = 100 / Math.max(items.length - 1, 1);
  return (
    <PeriodFrame items={items} format={format} ticks={ticks}>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none">
        {!even && points.length > 1 && <polygon points={`${points[0]?.x},${zero} ${line} ${points.at(-1)?.x},${zero}`} />}
        <polyline points={line} vectorEffect="non-scaling-stroke" />
        {/* No length and round ends: a dot whatever the shape of the card. */}
        {even && points.map(({ x, y }) => <path key={x} d={`M${x} ${y}h0`} vectorEffect="non-scaling-stroke" />)}
        {/* The figure of each period under the pointer, wider than the line. */}
        {points.map(({ x }, index) => {
          const item = items[index];
          return item && (
            <rect key={item.label} x={x - width / 2} width={width} height="100">
              <title>{`${pointLabel(item.label, true)}: ${reportNumber(item.value, locale)}`}</title>
            </rect>
          );
        })}
      </svg>
    </PeriodFrame>
  );
}

function PeriodLabels({ items }: { items: ReportPoint[] }) {
  return (
    <p className="report-plot__periods" aria-hidden="true">
      {spreadIndexes(items.length, 5).map((index) => <span key={index}>{pointLabel(items[index]?.label ?? null, true)}</span>)}
    </p>
  );
}

function PeriodColumns({ items, format }: { items: ReportPoint[]; format: FigureFormat }) {
  const locale = useContext(ReportLocale);
  const labelled = items.length <= LABELLED_COLUMNS;
  const ticks = axisTicks(items);
  const span = (ticks[0] ?? 1) - (ticks.at(-1) ?? 0) || 1;
  const largest = Math.max(...items.map((item) => Math.abs(item.value)), 0) || 1;
  const columns = (
    <ul className="report-columns">
      {items.map((item) => (
        <li key={item.label ?? "\0"} title={`${pointLabel(item.label, true)}: ${reportNumber(item.value, locale)}`}>
          <span className="report-columns__track">
            {labelled && <span className="report-columns__value">{chartFigure(item.value, format, locale)}</span>}
            <span aria-hidden="true" style={{ "--size": Math.abs(item.value) / (labelled ? largest : span) } as CSSProperties} />
          </span>
          {labelled && <span className="report-columns__label">{pointLabel(item.label, true)}</span>}
        </li>
      ))}
    </ul>
  );
  if (labelled) return columns;
  return <PeriodFrame items={items} format={format} ticks={ticks}>{columns}</PeriodFrame>;
}

function ShareRing({ items }: { items: ReportPoint[] }) {
  const locale = useContext(ReportLocale);
  const parts = shares(items);
  return (
    <div className="report-share">
      <svg viewBox="0 0 42 42" aria-hidden="true">
        {parts.map(({ item, from, size, percent }) => (
          // A hair of the card shows between two parts.
          <circle key={item.label ?? "\0"} cx="21" cy="21" r="15.915" pathLength="100" strokeDasharray={`${Math.max(size * 100 - 0.8, 0.4)} 100`} strokeDashoffset={-from * 100} transform="rotate(-90 21 21)">
            <title>{`${pointLabel(item.label, false)}: ${reportNumber(item.value, locale)} (${percent})`}</title>
          </circle>
        ))}
      </svg>
      <ul>
        {parts.map(({ item, percent }) => (
          <li key={item.label ?? "\0"}>
            <span title={pointLabel(item.label, false)}>{pointLabel(item.label, false)}</span>
            <strong>{percent}</strong>
          </li>
        ))}
      </ul>
    </div>
  );
}
