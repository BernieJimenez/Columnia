import { useEffect, useEffectEvent, useState, type CSSProperties } from "react";

import {
  getReportPreview,
  type ReportDesign,
  type ReportMetric,
  type ReportPreview,
  type ReportRequest,
  type ReportVisual,
} from "../../bridge";
import { errorMessage } from "../../bridge/errors";
import { ModalDialog } from "../../components/ModalDialog";
import { linePoints, lineSummary, metricLabel, pointLabel, reportNumber, REPORT_TEMPLATES } from "./reportModel";
import "./report-designer.css";

interface ReportDesignerProps {
  /** The design already chosen, to start from it. */
  design: ReportDesign | null;
  onUse: (design: ReportDesign) => void;
  onClose: () => void;
}

const MAX_CATEGORIES = 2;
/** Above this height a filter shows its values; below, it is a drop-down list. */
const SLICER_LIST_HEIGHT = 120;

function initialRequest(design: ReportDesign | null): ReportRequest {
  if (!design) return { template: "summary" };
  return {
    template: design.template,
    metric: design.metric,
    ...(design.date === null ? {} : { date: design.date }),
    categories: design.categories,
  };
}

/** Full-screen design of the Power BI page: a template, its columns and the live preview. */
export function ReportDesigner({ design, onUse, onClose }: ReportDesignerProps) {
  const [request, setRequest] = useState(() => initialRequest(design));
  const [preview, setPreview] = useState<ReportPreview | null>(null);
  const [status, setStatus] = useState<{ kind: "loading" } | { kind: "ready" } | { kind: "error"; message: string }>({
    kind: "loading",
  });

  const load = useEffectEvent((asked: ReportRequest, isCurrent: () => boolean) => {
    setStatus({ kind: "loading" });
    getReportPreview(asked).then(
      (next) => {
        if (!isCurrent()) return;
        setPreview(next);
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
  const categories = preview?.design.categories ?? [];
  // As text, Power BI can neither add a column up nor place it in time.
  const textColumns = [...(preview?.options.textDates ?? []), ...(preview?.options.textNumbers ?? [])];
  const usesMetric = request.template !== "detail";
  const usesDate = request.template === "summary" || request.template === "evolution";
  // Evolución only has room for one chart of categories.
  const categorySlots = request.template === "evolution" ? 1 : MAX_CATEGORIES;
  const canUse = status.kind === "ready" && preview !== null && preview.unavailable === null;

  function chooseCategory(slot: number, column: string) {
    const next = [...categories];
    if (column === "") next.splice(slot, 1);
    else next[slot] = column;
    setRequest({ ...request, categories: next });
  }

  return (
    <ModalDialog role="dialog" variant="fullscreen" labelledBy="report-designer-title" describedBy="report-designer-intro" onDismiss={onClose}>
      <div className="report-designer">
        <header className="report-designer__header">
          <div>
            <h2 id="report-designer-title">Diseñar el informe</h2>
            <p id="report-designer-intro">Elige una variante. Se rellena con todas tus filas, y en Power BI podrás retocarla.</p>
          </div>
          <button type="button" className="secondary-action" onClick={onClose}>Cerrar</button>
        </header>
        <form className="report-designer__controls" onSubmit={(event) => event.preventDefault()}>
          <fieldset className="report-designer__templates">
            <legend>Variante</legend>
            {REPORT_TEMPLATES.map((template) => (
              <label key={template.id}>
                <input
                  type="radio"
                  name="report-template"
                  checked={request.template === template.id}
                  onChange={() => setRequest({ ...request, template: template.id })}
                />
                <span>
                  <strong>{template.label}</strong>
                  <small>{template.description}</small>
                </span>
              </label>
            ))}
          </fieldset>
          {preview && usesMetric && (
            <label className="report-designer__field">
              Qué medir
              <select
                value={JSON.stringify(preview.design.metric)}
                onChange={(event) => setRequest({ ...request, metric: JSON.parse(event.target.value) as ReportMetric })}
              >
                {metrics.map((metric) => (
                  <option key={JSON.stringify(metric)} value={JSON.stringify(metric)}>{metricLabel(metric)}</option>
                ))}
              </select>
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
                {slot === 0 ? (filters ? "Filtrar por" : "Comparar por") : "Y también por"}
                <select value={categories[slot] ?? ""} onChange={(event) => chooseCategory(slot, event.target.value)}>
                  <option value="">Ninguna</option>
                  {offered.map((column) => <option key={column} value={column}>{column}</option>)}
                </select>
              </label>
            );
          })}
          {textColumns.length > 0 && (
            <p className="report-designer__hint">
              {textColumns.length === 1
                ? `${textColumns[0]} está guardada como texto.`
                : `${textColumns.slice(0, -1).join(", ")} y ${textColumns.at(-1)} están guardadas como texto.`}
              {" "}Para usarlas como fecha o número, cambia su tipo en Limpiar.
            </p>
          )}
        </form>
        <section className="report-designer__stage" aria-labelledby="report-preview-title" aria-busy={status.kind === "loading"}>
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
          {status.kind !== "error" && !preview && <p className="report-designer__waiting">Calculando la vista previa…</p>}
          {status.kind !== "error" && preview?.unavailable && (
            <div className="notice"><p>{preview.unavailable}</p></div>
          )}
          {status.kind !== "error" && preview && preview.visuals.length > 0 && (
            <div className="report-page">
              <div className="report-page__canvas" style={{ aspectRatio: `${preview.width} / ${preview.height}` }}>
                {preview.visuals.map((visual) => (
                  <Visual key={visual.id} visual={visual} pageWidth={preview.width} pageHeight={preview.height} />
                ))}
              </div>
            </div>
          )}
        </section>
        <footer className="report-designer__footer">
          <p>Power BI abre el informe vacío: pulsa «Actualizar ahora» allí para cargar los datos.</p>
          <button
            type="button"
            className="primary-action"
            aria-disabled={!canUse || undefined}
            onClick={() => {
              if (canUse) onUse(preview.design);
            }}
          >
            Usar este diseño
          </button>
        </footer>
      </div>
    </ModalDialog>
  );
}

function Visual({ visual, pageWidth, pageHeight }: { visual: ReportVisual; pageWidth: number; pageHeight: number }) {
  const percent = (value: number, total: number) => `${(value / total) * 100}%`;
  const style = {
    "--left": percent(visual.x, pageWidth),
    "--top": percent(visual.y, pageHeight),
    "--width": percent(visual.width, pageWidth),
    "--height": percent(visual.height, pageHeight),
  } as CSSProperties;
  return (
    <figure className={`report-visual report-visual--${visual.content.kind}`} style={style}>
      <figcaption>{visual.title}</figcaption>
      <VisualContent visual={visual} />
    </figure>
  );
}

function VisualContent({ visual }: { visual: ReportVisual }) {
  const { content } = visual;
  switch (content.kind) {
    case "card":
      return <p className="report-card">{reportNumber(content.value)}</p>;
    case "bars":
    case "columns": {
      const period = content.kind === "columns";
      const largest = Math.max(...content.items.map((item) => Math.abs(item.value)), 0) || 1;
      if (content.items.length === 0) return <p className="report-visual__more">Sin datos</p>;
      return (
        <>
          <ul className="report-bars">
            {content.items.map((item) => (
              <li key={item.label ?? "\0"}>
                <span className="report-bars__label">{pointLabel(item.label, period)}</span>
                <span className="report-bars__track" aria-hidden="true">
                  <span style={{ "--size": `${(Math.abs(item.value) / largest) * 100}%` } as CSSProperties} />
                </span>
                <span className="report-bars__value">{reportNumber(item.value)}</span>
              </li>
            ))}
          </ul>
          {content.moreCount > 0 && <p className="report-visual__more">Y {reportNumber(content.moreCount)} más en Power BI</p>}
        </>
      );
    }
    case "line": {
      const { points, top, bottom } = linePoints(content.items);
      return (
        <div className="report-line" role="img" aria-label={lineSummary(content.items)}>
          <span className="report-line__axis"><span>{reportNumber(top)}</span><span>{reportNumber(bottom)}</span></span>
          <svg viewBox="0 0 100 100" preserveAspectRatio="none">
            <polyline points={points} vectorEffect="non-scaling-stroke" />
          </svg>
          <span className="report-line__periods">
            <span>{pointLabel(content.items[0]?.label ?? null, true)}</span>
            {content.items.length > 1 && <span>{pointLabel(content.items.at(-1)?.label ?? null, true)}</span>}
          </span>
        </div>
      );
    }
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
            <thead><tr>{content.columns.map((column) => <th key={column} scope="col">{column}</th>)}</tr></thead>
            <tbody>
              {content.rows.map((row, index) => (
                <tr key={index}>{row.map((cell, column) => <td key={content.columns[column]}>{cell}</td>)}</tr>
              ))}
            </tbody>
          </table>
        </div>
      );
  }
}
