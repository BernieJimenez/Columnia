import { useEffect, useRef, useState } from "react";

import type { DatasetProfile, DuplicateExamples, SafeCorrectionOptions, SafeCorrectionsPreview, SafeCorrectionsPreviewOptions } from "../../bridge";
import { busyDescribedBy } from "../../busyReasons";
import { plural } from "../../plural";
import { CellText } from "../../components/CellText";
import { Icon, type IconName } from "../../components/Icon";
import { MissingValue } from "../../components/MissingValue";
import { CleanedPreview } from "./CleanedPreview";
import "./prepare.css";
import {
  applyLabel,
  dateExample,
  dateExamples,
  defaultProposalSelection,
  firstChanges,
  hasAmbiguousDates,
  resolvedDateColumns,
  savedChangesLeft,
  savedDateOrder,
  savedProposalSelection,
  datesItemTitle,
  imputationExamples,
  proposalItemTitle,
  proposalOptions,
  selectedProposalCount,
  uncheckedProposalNote,
  type DateOrder,
  type ProposalItem,
  type ProposalItemId,
  type ProposalSelection,
} from "./proposalModel";
import { cleaningDecision, recipeSummary, type ProposalDecisions, type TaskPlan } from "./taskPlan";

export interface ProposalResult {
  before: DatasetProfile;
  /** `null` while the profile of the new dataset is still being computed (UX-10). */
  after: DatasetProfile | null;
  /** What the proposal applied, one line per kind of change. */
  changes: string[];
  /** What was left unchecked: it is not insisted on. */
  declined?: ProposalItemId[];
}

interface PrepareProposalProps {
  items: ProposalItem[];
  columnCount: number;
  busy: boolean;
  /**
   * While this proposal is being applied, what its primary says instead of
   * «Aplicar…» («Aplicando la propuesta… 40 %»); null otherwise.
   */
  applyingLabel?: string | null;
  canUndo: boolean;
  result: ProposalResult | null;
  onApply: (options: SafeCorrectionOptions, decisions: ProposalDecisions) => void;
  /** Simulates the selected chain: what «Rellenar» fills and how the rows will look. */
  onPreview?: (options: SafeCorrectionsPreviewOptions) => Promise<SafeCorrectionsPreview>;
  /** Real repeated rows, read once when «Ver» of the duplicates opens. */
  onDuplicateExamples?: () => Promise<DuplicateExamples | null>;
  onUndo: () => void;
  onDismissResult: () => void;
  /** «Continuar a Entregar», the primary action once the changes are applied. */
  onContinue?: () => void;
  /** Nulls and columns the proposal does not fill; null when there are none. */
  unfilledNulls?: { count: number; columns: number } | null;
  /** Takes the person to those nulls in «Corregir columna por columna». */
  onShowNulls?: () => void;
  /** Something is left that only the person can decide: the data is not clean. */
  pendingDecisions?: boolean;
  /** The reusable task in use: its decisions come marked and its recipe is one more change. */
  task?: TaskPlan | null;
  /** The name of a saved task for these same columns. */
  matchingTask?: string | undefined;
  onRepeatTask?: (() => void) | undefined;
  /** Columns whose name «Normalizar» would change: only listed if the task did it. */
  renameCount?: number;
  /** Opens the recipe of the task in «Transformar columnas». */
  onOpenRecipe?: () => void;
}

type StepQuestion = { question: string; yes: string; no: string };

/** One and many: the question agrees in number with the figure of its hint. */
const STEP_QUESTIONS: Record<ProposalItemId, { one: StepQuestion; many: StepQuestion }> = {
  sentinels: {
    one: { question: "¿Convertimos el marcador «sin dato» en nulo?", yes: "Sí, convertirlo", no: "No, dejarlo como texto" },
    many: { question: "¿Convertimos los marcadores «sin dato» en nulos?", yes: "Sí, convertirlos", no: "No, dejarlos como texto" },
  },
  trim: {
    one: { question: "¿Recortamos los espacios sobrantes de la celda?", yes: "Sí, recortar", no: "No, dejarla" },
    many: { question: "¿Recortamos los espacios sobrantes de las celdas?", yes: "Sí, recortar", no: "No, dejarlas" },
  },
  variants: {
    one: { question: "¿Unimos el valor escrito de otra forma?", yes: "Sí, unirlo a la forma más repetida", no: "No, puede ser un valor distinto" },
    many: { question: "¿Unimos los valores escritos de otra forma?", yes: "Sí, unirlos a la forma más repetida", no: "No, pueden ser valores distintos" },
  },
  types: {
    one: { question: "¿Convertimos a número la columna que solo tiene números?", yes: "Sí, convertirla", no: "No, dejarla como texto" },
    many: { question: "¿Convertimos a número las columnas que solo tienen números?", yes: "Sí, convertirlas", no: "No, dejarlas como texto" },
  },
  textNumbers: {
    one: { question: "¿Convertimos a número la columna que tiene algún texto?", yes: "Sí, y dejar esos textos como nulos", no: "No, dejarla como texto" },
    many: { question: "¿Convertimos a número las columnas que tienen algún texto?", yes: "Sí, y dejar esos textos como nulos", no: "No, dejarlas como texto" },
  },
  dates: {
    one: { question: "¿Convertimos a fecha la columna que solo tiene fechas?", yes: "Sí, convertirla", no: "No, dejarla como texto" },
    many: { question: "¿Convertimos a fecha las columnas que solo tienen fechas?", yes: "Sí, convertirlas", no: "No, dejarlas como texto" },
  },
  duplicates: {
    one: { question: "¿Quitamos la fila duplicada?", yes: "Sí, quitarla", no: "No, puede ser un registro distinto" },
    many: { question: "¿Quitamos las filas duplicadas?", yes: "Sí, quitarlas", no: "No, pueden ser registros distintos" },
  },
  amount: {
    one: { question: "¿Añadimos la columna «Importe»?", yes: "Sí, añadirla", no: "No, dejar las columnas como están" },
    many: { question: "¿Añadimos la columna «Importe»?", yes: "Sí, añadirla", no: "No, dejar las columnas como están" },
  },
  totalRows: {
    one: { question: "¿Quitamos la fila de total?", yes: "Sí, quitarla", no: "No, es un dato más" },
    many: { question: "¿Quitamos las filas de total?", yes: "Sí, quitarlas", no: "No, son datos" },
  },
  encoding: {
    one: { question: "¿Corregimos los acentos rotos?", yes: "Sí, corregirlos", no: "No, dejarlos como están" },
    many: { question: "¿Corregimos los acentos rotos?", yes: "Sí, corregirlos", no: "No, dejarlos como están" },
  },
  emptyColumns: {
    one: { question: "¿Quitamos la columna vacía?", yes: "Sí, quitarla", no: "No, dejarla" },
    many: { question: "¿Quitamos las columnas vacías?", yes: "Sí, quitarlas", no: "No, dejarlas" },
  },
  impute: {
    one: { question: "¿Rellenamos el nulo?", yes: "Sí, rellenarlo", no: "No, dejarlo como nulo" },
    many: { question: "¿Rellenamos los nulos?", yes: "Sí, rellenarlos", no: "No, dejarlos como nulos" },
  },
};

/** Whether the first figure of a title is 1: «Convertir 1 columna a número». */
function firstFigureIsOne(title: string): boolean {
  // «Convertir «importe» a número»: one column, named instead of counted.
  if (/^(Convertir «|Quitar la )/.test(title)) return true;
  return title.match(/\d(?:[\d.,   ]*\d)?/)?.[0] === "1";
}

/**
 * Empty cells plus text markers such as «N/A»: both mean the value is missing,
 * so converting markers into real gaps does not read as a regression.
 */
function missingTotal(profile: DatasetProfile): number {
  return profile.columns.reduce(
    (total, column) => total + column.nullCount + (column.sentinelCount ?? 0),
    0,
  );
}

const MAX_BEFORE_AFTER_ROWS = 8;
const NO_ITEMS: ProposalItem[] = [];

const ITEM_ICONS: Record<ProposalItemId, IconName> = {
  sentinels: "empty",
  trim: "trim",
  variants: "combine",
  types: "number",
  textNumbers: "number",
  dates: "calendar",
  duplicates: "copies",
  impute: "fill",
  amount: "number",
  totalRows: "table",
  encoding: "text",
  emptyColumns: "columns",
};

const ITEM_TONES: Record<ProposalItemId, string> = {
  sentinels: "graphite",
  trim: "blue",
  variants: "green",
  types: "violet",
  textNumbers: "graphite",
  dates: "red",
  duplicates: "amber",
  impute: "pink",
  amount: "blue",
  totalRows: "amber",
  encoding: "green",
  emptyColumns: "graphite",
};

/** The title with its first figure stressed; a digit inside a «column name» is not a figure. */
function stressFigure(title: string) {
  const match = /^([^«\d]*)(\d[\d.]*)(.*)$/.exec(title);
  return match ? <span>{match[1]}<strong>{match[2]}</strong>{match[3]}</span> : <span>{title}</span>;
}

/** The proposal starts as Columnia suggests or, with a task, as it was left. */
function initialSelection(items: ProposalItem[], task: TaskPlan | null): ProposalSelection {
  return task?.cleaning ? savedProposalSelection(items, task.cleaning) : defaultProposalSelection(items);
}

function initialDateOrder(items: ProposalItem[], task: TaskPlan | null): DateOrder | null {
  return task?.cleaning ? savedDateOrder(items, task.cleaning) : null;
}

export function PrepareProposal({
  items: proposed,
  columnCount,
  busy,
  applyingLabel = null,
  canUndo,
  result,
  onApply,
  onPreview,
  onDuplicateExamples,
  onUndo,
  onDismissResult,
  onContinue,
  unfilledNulls = null,
  onShowNulls,
  pendingDecisions = false,
  task = null,
  matchingTask,
  onRepeatTask,
  renameCount = 0,
  onOpenRecipe,
}: PrepareProposalProps) {
  const savedCleaning = task?.cleaning ?? null;
  const recipe = task?.recipe ?? null;
  const [recipeChecked, setRecipeChecked] = useState(true);
  // The task ran the recipe first: its cleaning was decided on the result, so
  // the proposal waits for it.
  const recipeGoesFirst = recipe !== null && recipeChecked && savedCleaning?.recipeFirst === true;
  const items = recipeGoesFirst ? NO_ITEMS : proposed;
  const renames = !recipeGoesFirst && savedCleaning?.normalizeColumnNames === true && renameCount > 0;
  const signature = JSON.stringify([proposed.map((item) => `${item.id}:${item.title}`), task?.name, savedCleaning]);
  const [selection, setSelection] = useState<ProposalSelection>(() => initialSelection(proposed, task));
  // The rows whose «Ver» is open.
  const [openRows, setOpenRows] = useState<ReadonlySet<ProposalItemId>>(new Set());
  const [mode, setMode] = useState<"proposal" | "steps">("proposal");
  const [step, setStep] = useState(0);
  const [normalizeNames, setNormalizeNames] = useState(savedCleaning?.normalizeColumnNames ?? false);
  // One answer for every column whose dates read both ways (01/02/2024).
  const [ambiguousDateOrder, setAmbiguousDateOrder] = useState<DateOrder | null>(() => initialDateOrder(proposed, task));

  const [shownSignature, setShownSignature] = useState(signature);
  if (shownSignature !== signature) {
    setShownSignature(signature);
    setSelection(initialSelection(proposed, task));
    setAmbiguousDateOrder(initialDateOrder(proposed, task));
    setRecipeChecked(true);
    setOpenRows(new Set());
    setMode("proposal");
    setStep(0);
    setNormalizeNames(savedCleaning?.normalizeColumnNames ?? false);
  }

  /** Sends what is checked and, for a task that repeats it, what was left unchecked. */
  const first = firstChanges(items, selection);
  function apply(options: SafeCorrectionOptions) {
    onApply(options, {
      cleaning: cleaningDecision(options, items.filter((item) => !selection[item.id]).map((item) => item.id)),
      ...(first.length > 0 ? { first } : {}),
      ...(recipe && recipeChecked ? { recipe } : {}),
    });
  }

  // Filling gaps and removing duplicates depend on the rest of the chain
  // (markers become gaps, trimmed spaces make rows identical), so while one of
  // them is checked the engine simulates the selection and the proposal shows
  // that (FUN-12).
  const dependsOnChain = (selection.impute && items.some((item) => item.id === "impute"))
    || (selection.duplicates && (selection.trim || selection.variants) && items.some((item) => item.id === "duplicates"));
  const previewKey = onPreview && items.length > 0 && !result
    ? JSON.stringify([signature, {
        ...proposalOptions(items, selection, false, ambiguousDateOrder),
        ...(first.some(({ change }) => change === "encoding") ? { fixEncoding: true } : {}),
        ...(first.some(({ change }) => change === "totalRows") ? { removeTotals: true } : {}),
      }])
    : null;
  const [fills, setFills] = useState<{ key: string; preview: SafeCorrectionsPreview | null } | null>(null);
  // One simulation at a time: each reads the whole dataset, so quick clicks only
  // ask for the last selection once the running one ends.
  const simulating = useRef(false);
  useEffect(() => {
    if (previewKey === null || !onPreview || simulating.current || fills?.key === previewKey) return;
    simulating.current = true;
    const finish = (preview: SafeCorrectionsPreview | null) => {
      simulating.current = false;
      setFills({ key: previewKey, preview });
    };
    const [, options] = JSON.parse(previewKey) as [string, SafeCorrectionsPreviewOptions];
    // Without a simulation the profile estimate stays visible.
    onPreview(options).then(finish, () => finish(null));
  }, [previewKey, onPreview, fills]);
  // Read on demand, and only once per proposal: on a large file it takes time.
  const [repeated, setRepeated] = useState<{ items: ProposalItem[]; data: DuplicateExamples | null } | null>(null);
  const askedRepeated = useRef<ProposalItem[] | null>(null);
  const showsDuplicates = mode === "steps" ? items[step]?.id === "duplicates" : openRows.has("duplicates");
  useEffect(() => {
    if (!showsDuplicates || !onDuplicateExamples || askedRepeated.current === items) return;
    askedRepeated.current = items;
    const keep = (data: DuplicateExamples | null) => setRepeated({ items, data });
    onDuplicateExamples().then(keep, () => keep(null));
  }, [showsDuplicates, items, onDuplicateExamples]);
  // ACC-17: «Siguiente», «Atrás», «Personalizar» and «Aplicar» replace the
  // button just pressed; the new view's title takes the focus instead of
  // leaving it on the page body. Not on the first render, except for the
  // result: the proposal unmounts while the change runs, so «Listo: cambios
  // aplicados» takes the focus when it appears.
  const titleRef = useRef<HTMLHeadingElement & HTMLLegendElement>(null);
  const view = `${result ? "result" : mode}-${step}`;
  const shownView = useRef<string | null>(result ? null : view);
  useEffect(() => {
    if (shownView.current === view) return;
    shownView.current = view;
    titleRef.current?.focus();
  }, [view]);
  const previewReady = previewKey === null || fills?.key === previewKey;
  // Only the titles that depend on the chain wait for it; the rest apply at once.
  const fillsReady = !dependsOnChain || previewReady;
  const preview = dependsOnChain && previewReady && previewKey !== null ? fills?.preview ?? null : null;
  const titleOf = (item: ProposalItem) => (
    item.id === "impute" && !fillsReady
      ? "Rellenar nulos: calculando cuántos…"
      : item.id === "duplicates" && selection.duplicates && !fillsReady
        ? "Quitar filas duplicadas: calculando cuántas…"
      : item.id === "dates"
        ? datesItemTitle(item, ambiguousDateOrder)
        : proposalItemTitle(item, selection, preview)
  );

  if (result) {
    // Only the figures that moved: the list above already says what changed.
    const after = result.after;
    // The first pass can uncover more: without its «TOTAL», a column is dates.
    const goesOn = after !== null && (savedCleaning
      ? savedChangesLeft(proposed, savedCleaning)
      : proposed.some((item) => defaultProposalSelection(proposed)[item.id] && !result.declined?.includes(item.id)));
    const rows = after === null ? [] : [
      { label: "Filas", before: result.before.rowCount, after: after.rowCount },
      { label: "Nulos y marcadores «sin dato»", before: missingTotal(result.before), after: missingTotal(after) },
      { label: "Filas duplicadas", before: result.before.duplicateRowCount, after: after.duplicateRowCount },
      { label: "Columnas", before: result.before.columns.length, after: after.columns.length },
    ].filter((row) => row.before !== row.after);
    return (
      <section className="prepare-proposal" aria-labelledby="prepare-result-title">
        <div role="status">
          <h3 id="prepare-result-title" ref={titleRef} tabIndex={-1} className="prepare-proposal__title">Listo: cambios aplicados</h3>
        </div>
        {result.changes.length > 0 && (
          <ul className="prepare-proposal__changes" aria-label="Cambios aplicados">
            {result.changes.map((change) => <li key={change}>{change}</li>)}
          </ul>
        )}
        {after === null && (
          <p className="prepare-proposal__pending" role="status">Calculando las cifras de antes y después…</p>
        )}
        {rows.length > 0 && (
          <dl className="prepare-proposal__result">
            {rows.map((row) => (
              <div key={row.label}>
                <dt>{row.label}</dt>
                <dd>{row.before.toLocaleString("es-ES")} → <strong>{row.after.toLocaleString("es-ES")}</strong></dd>
              </div>
            ))}
          </dl>
        )}
        {/* The work of this step is done: moving on is the primary action. */}
        <div className="prepare-proposal__actions">
          {goesOn && (
            <button type="button" className="prepare-proposal__primary" onClick={onDismissResult}>
              Seguir limpiando
            </button>
          )}
          {onContinue && (
            <button type="button" className={goesOn ? "secondary-action" : "prepare-proposal__primary"} onClick={onContinue}>
              Continuar a Entregar
            </button>
          )}
          <button
            type="button"
            className="secondary-action"
            aria-label="Deshacer estos cambios"
            aria-disabled={busy || !canUndo || undefined}
            aria-describedby={busyDescribedBy(busy)}
            onClick={() => { if (!busy && canUndo) onUndo(); }}
          >
            Deshacer
          </button>
          {!goesOn && (after === null || proposed.length > 0) && (
            <button type="button" className="prepare-proposal__link" onClick={onDismissResult}>
              Ver qué más se puede mejorar
            </button>
          )}
        </div>
      </section>
    );
  }

  const disabled = busy;
  // «Convertir a fecha» checked with only ambiguous columns and no answer yet.
  const datesItem = items.find((item) => item.id === "dates");
  const datesPending = Boolean(selection.dates && datesItem && resolvedDateColumns(datesItem, ambiguousDateOrder).length === 0);

  // «¿Cómo se lee…?» for the dates whose order is ambiguous, in both modes.
  function dateOrderQuestion(item: ProposalItem) {
                const sample = item.dateColumns?.find((column) => column.order === null)?.sample ?? "01/02/2024";
                const options: { order: DateOrder; label: string }[] = [
                  { order: "dmy", label: `Día/mes: ${dateExample(sample, "dmy") ?? ""}` },
                  { order: "mdy", label: `Mes/día: ${dateExample(sample, "mdy") ?? ""}` },
                ];
                return (
                  <fieldset className="prepare-proposal__date-order" disabled={disabled} aria-describedby={busyDescribedBy(disabled)}>
                    <legend>¿Cómo se lee «{sample}»?</legend>
                    {options.map((option) => (
                      <label key={option.order} className="prepare-proposal__option">
                        <input
                          type="radio"
                          name="prepare-date-order"
                          checked={ambiguousDateOrder === option.order}
                          onChange={() => {
                            setAmbiguousDateOrder(option.order);
                            setSelection((previous) => ({ ...previous, dates: true }));
                          }}
                        />
                        {option.label}
                      </label>
                    ))}
                  </fieldset>
                );
              }

  if (mode === "steps") {
    const totalSteps = items.length + (recipe ? 2 : 1);
    const isNamesStep = step === totalSteps - 1;
    const recipeStep = recipe && step === items.length ? recipe : null;
    const applyBlocked = disabled || !fillsReady || datesPending
      || (selectedProposalCount(items, selection) === 0 && !normalizeNames && !(recipe && recipeChecked));
    const current = isNamesStep || recipeStep ? null : items[step];
    const currentTitle = current ? titleOf(current) : "";
    const question = current
      ? STEP_QUESTIONS[current.id][firstFigureIsOne(currentTitle) ? "one" : "many"]
      : recipeStep
      ? { question: `¿Aplicamos la receta «${recipeStep.name}»?`, yes: "Sí, aplicarla", no: "No, por ahora" }
      : { question: columnCount === 1 ? "¿Normalizamos el nombre de la columna?" : `¿Normalizamos los nombres de las ${columnCount} columnas?`, yes: "Sí, normalizar", no: columnCount === 1 ? "No, dejarlo" : "No, dejarlos" };
    const hint = current ? `${currentTitle}. ${current.hint}` : recipeStep ? recipeSummary(recipeStep.recipe) : "Minúsculas y sin espacios. Puede afectar consultas e integraciones.";
    const value = current ? selection[current.id] : recipeStep ? recipeChecked : normalizeNames;
    const choose = (next: boolean) => {
      if (current) setSelection((previous) => ({ ...previous, [current.id]: next }));
      else if (recipeStep) setRecipeChecked(next);
      else setNormalizeNames(next);
    };
    return (
      <section className="prepare-proposal" aria-labelledby="prepare-step-title">
        <p className="prepare-proposal__progress">Paso {step + 1} de {totalSteps}</p>
        <div className="prepare-proposal__bar" aria-hidden="true">
          <span style={{ width: `${Math.round(((step + 1) / totalSteps) * 100)}%` }} />
        </div>
        <fieldset className="prepare-proposal__step" disabled={disabled} aria-describedby={busyDescribedBy(disabled)}>
          <legend id="prepare-step-title" ref={titleRef} tabIndex={-1} className="prepare-proposal__title">{question.question}</legend>
          <p className="prepare-proposal__lead">{hint}</p>
          {[true, false].map((option) => (
            <label key={String(option)} className="prepare-proposal__option">
              <input
                type="radio"
                name={`prepare-step-${step}`}
                checked={value === option}
                onChange={() => choose(option)}
              />
              {option ? question.yes : question.no}
            </label>
          ))}
        </fieldset>
        {current && ["sentinels", "variants", "textNumbers", "duplicates", "amount"].includes(current.id) && details(current, currentTitle, false)}
        {current?.id === "dates" && value && hasAmbiguousDates(current) && dateOrderQuestion(current)}
        <div className="prepare-proposal__actions">
          <button
            type="button"
            className="secondary-action"
            onClick={() => (step === 0 ? setMode("proposal") : setStep(step - 1))}
          >
            {step === 0 ? "Volver a la propuesta" : "Atrás"}
          </button>
          {isNamesStep ? (
            <button
              type="button"
              className="prepare-proposal__primary"
              aria-disabled={applyBlocked || undefined}
              aria-busy={applyingLabel !== null || undefined}
              aria-describedby={busyDescribedBy(disabled)}
              onClick={() => { if (!applyBlocked) apply(proposalOptions(items, selection, normalizeNames, ambiguousDateOrder)); }}
            >
              {applyingLabel ?? "Aplicar"}
            </button>
          ) : (
            <button type="button" className="prepare-proposal__primary" onClick={() => setStep(step + 1)}>
              Siguiente
            </button>
          )}
        </div>
      </section>
    );
  }

  // One click instead of going to Cargar to look for it.
  const offer = !task && matchingTask && onRepeatTask && (
    <p className="prepare-proposal__lead">
      Tiene las columnas de tu tarea «{matchingTask}».{" "}
      <button type="button" className="prepare-proposal__link" onClick={onRepeatTask}>Repetirla</button>
    </p>
  );
  const total = items.length + (recipe ? 1 : 0) + (renames ? 1 : 0);
  if (total === 0) {
    return (
      <section className="prepare-proposal" aria-labelledby="prepare-proposal-title">
        <h3 id="prepare-proposal-title" ref={titleRef} tabIndex={-1} className="prepare-proposal__title">
          {unfilledNulls || pendingDecisions ? "Nada que corregir automáticamente" : "Tus datos ya están limpios"}
        </h3>
        {offer}
        {unfilledNulls && (
          <p className="prepare-proposal__lead">
            Quedan {plural(unfilledNulls.count, "nulo", "nulos")} en {plural(unfilledNulls.columns, "columna", "columnas")} que decides tú.
          </p>
        )}
        <div className="prepare-proposal__actions">
          {unfilledNulls && onShowNulls && (
            <button type="button" className="secondary-action" onClick={onShowNulls}>
              Ver nulos
            </button>
          )}
          <button type="button" className="prepare-proposal__link" aria-disabled={disabled || undefined} aria-describedby={busyDescribedBy(disabled)} onClick={() => { if (!disabled) { setMode("steps"); setStep(0); } }}>
            Personalizar paso a paso
          </button>
        </div>
      </section>
    );
  }

  const count = selectedProposalCount(items, selection) + (recipe && recipeChecked ? 1 : 0) + (renames && normalizeNames ? 1 : 0);
  const applyBlocked = disabled || count === 0 || !fillsReady || datesPending;
  const uncheckedNote = uncheckedProposalNote(items, selection, ambiguousDateOrder, titleOf);
  /** What one change does, with its before and after when there are examples. */
  function details(item: ProposalItem, title: string, withHint = true) {
    const hint = withHint ? <p id={`prepare-hint-${item.id}`}>{item.hint}</p> : null;
    if (item.id === "impute" && selection.impute && !fillsReady) return <>{hint}<p>Calculando qué se rellenará…</p></>;
    if (item.id === "duplicates") return <>{hint}{onDuplicateExamples && repeatedRows(title)}</>;
    if (item.id === "amount") {
      return (
        <>
          {hint}
          {item.examples.length > 0 && (
            <ul aria-label={`Ejemplos: ${title}`}>
              {item.examples.map((example, index) => <li key={index}>{example.before} = <strong>{example.after}</strong></li>)}
            </ul>
          )}
        </>
      );
    }
    const examples = item.id === "dates"
      ? dateExamples(item, ambiguousDateOrder)
      : item.id === "impute" && preview
        ? imputationExamples(preview)
        : item.examples;
    // The same before and after is shown once.
    const unique = [...new Map(examples.map((example) => (
      [`${example.column}\u0000${example.before ?? ""}\u0000${example.after}`, example]
    ))).values()];
    // Every filled column and every joined value keeps its row: the person
    // decides on that list.
    const rows = ["sentinels", "impute", "variants", "textNumbers"].includes(item.id) ? unique : unique.slice(0, MAX_BEFORE_AFTER_ROWS);
    if (rows.length === 0) return hint;
    // A cut list still names every column it leaves out.
    const listed = new Set(rows.map((example) => example.column));
    const rest = [...new Set([...unique.map((example) => example.column), ...(item.dateColumns ?? []).map((column) => column.name)])]
      .filter((column) => !listed.has(column));
    return (
      <>
      {hint}
      <div className="table-region" role="region" tabIndex={0} aria-label={`Antes y después: ${title}`}>
        <table>
          <thead>
            <tr><th scope="col">Columna</th><th scope="col">Antes</th><th scope="col">Después</th></tr>
          </thead>
          <tbody>
            {rows.map((example, index) => (
              <tr key={`${example.column}-${index}`}>
                <th scope="row">{example.column}</th>
                <td className="prepare-proposal__before">
                  {example.before === null ? <MissingValue /> : <CellText value={example.before} />}
                </td>
                <td>{example.after === null ? <MissingValue /> : <strong>{example.after}</strong>}{example.after === null && example.cells ? ` · ${example.cells}` : null}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {rest.length > 0 && <p>y {plural(rest.length, "columna más", "columnas más")}: {rest.join(", ")}.</p>}
      </>
    );
  }

  function repeatedRows(title: string) {
    if (repeated?.items !== items) return <p role="status">Buscando ejemplos de filas repetidas…</p>;
    const data = repeated.data;
    if (!data || data.rows.length === 0) return <p>No se pudieron mostrar ejemplos de estas filas.</p>;
    return (
      <div className="table-region" role="region" tabIndex={0} aria-label={`Filas repetidas: ${title}`}>
        <table>
          <thead>
            <tr>
              <th scope="col">Veces que sale</th>
              {data.columns.map((column) => <th key={column} scope="col">{column}</th>)}
            </tr>
          </thead>
          <tbody>
            {data.rows.map((row, index) => (
              <tr key={index}>
                <th scope="row">{row.count.toLocaleString("es-ES")}</th>
                {row.values.map((value, column) => (
                  <td key={data.columns[column] ?? column}>{value === null ? <MissingValue /> : <CellText value={value} />}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    );
  }

  // Without a simulation (a very large file) the list takes the whole width.
  const sample = fills?.preview?.sample ?? null;
  const showsSample = previewKey !== null && (sample !== null || fills === null);
  const proposal = (
    <section className="prepare-proposal" aria-labelledby="prepare-proposal-title">
      <h3 id="prepare-proposal-title" ref={titleRef} tabIndex={-1} className="prepare-proposal__title">
        {total === 1 ? "1 cosa por corregir" : `${total} cosas por corregir`}
      </h3>
      {task && <p className="prepare-proposal__lead">Marcado como en la tarea «{task.name}».</p>}
      {offer}
      <ul className="prepare-proposal__list" aria-describedby={uncheckedNote ? "prepare-unchecked-note" : undefined}>
        {items.map((item) => {
          const title = titleOf(item);
          const open = openRows.has(item.id);
          const described = [
            item.warning ? `prepare-warning-${item.id}` : null,
            open ? `prepare-hint-${item.id}` : null,
          ].filter(Boolean).join(" ");
          return (
            <li key={item.id} className="prepare-proposal__item">
              <div className="prepare-proposal__row">
                <input
                  id={`prepare-item-${item.id}`}
                  type="checkbox"
                  checked={selection[item.id]}
                  disabled={disabled}
                  aria-describedby={busyDescribedBy(disabled, described || undefined)}
                  onChange={(event) => setSelection((previous) => ({ ...previous, [item.id]: event.target.checked }))}
                />
                <label htmlFor={`prepare-item-${item.id}`}><span className="icon-tile" data-tone={ITEM_TONES[item.id]} aria-hidden="true"><Icon name={ITEM_ICONS[item.id]} /></span>{stressFigure(title)}</label>
                <button
                  type="button"
                  className="prepare-proposal__link"
                  aria-label={`Ver antes y después: ${title}`}
                  aria-expanded={open}
                  aria-controls={`prepare-detail-${item.id}`}
                  onClick={() => setOpenRows((previous) => {
                    const next = new Set(previous);
                    if (!next.delete(item.id)) next.add(item.id);
                    return next;
                  })}
                >
                  Ver
                </button>
              </div>
              {item.warning && <p id={`prepare-warning-${item.id}`} className="prepare-proposal__hint">{item.warning}</p>}
              <div id={`prepare-detail-${item.id}`} className="prepare-proposal__detail" hidden={!open}>
                {open && details(item, title)}
              </div>
              {item.id === "dates" && hasAmbiguousDates(item) && dateOrderQuestion(item)}
            </li>
          );
        })}
        {renames && (
          <li className="prepare-proposal__item">
            <div className="prepare-proposal__row">
              <input
                id="prepare-item-names"
                type="checkbox"
                checked={normalizeNames}
                disabled={disabled}
                aria-describedby={busyDescribedBy(disabled)}
                onChange={(event) => setNormalizeNames(event.target.checked)}
              />
              <label htmlFor="prepare-item-names">
                <span className="icon-tile" data-tone="graphite" aria-hidden="true"><Icon name="text" /></span>
                {stressFigure(`Normalizar ${plural(renameCount, "nombre de columna", "nombres de columna")}`)}
              </label>
            </div>
          </li>
        )}
        {recipe && (
          <li className="prepare-proposal__item">
            <div className="prepare-proposal__row">
              <input
                id="prepare-item-recipe"
                type="checkbox"
                checked={recipeChecked}
                disabled={disabled}
                aria-describedby={busyDescribedBy(disabled, "prepare-hint-recipe")}
                onChange={(event) => setRecipeChecked(event.target.checked)}
              />
              <label htmlFor="prepare-item-recipe">
                <span className="icon-tile" data-tone="violet" aria-hidden="true"><Icon name="transform" /></span>
                <span>Aplicar la receta «{recipe.name}»</span>
              </label>
              {onOpenRecipe && (
                <button type="button" className="prepare-proposal__link" aria-label={`Abrir la receta «${recipe.name}»`} onClick={onOpenRecipe}>
                  Abrir
                </button>
              )}
            </div>
            <p id="prepare-hint-recipe" className="prepare-proposal__hint">
              {recipeSummary(recipe.recipe)}{recipeGoesFirst && " Después verás el resto de la limpieza."}
            </p>
          </li>
        )}
      </ul>
      {uncheckedNote && <p id="prepare-unchecked-note" className="prepare-proposal__unchecked">{uncheckedNote}</p>}
      <div className="prepare-proposal__actions">
        <button
          type="button"
          className="prepare-proposal__primary"
          aria-disabled={applyBlocked || undefined}
          // While it applies it keeps its look and says so in its own text.
          aria-busy={applyingLabel !== null || undefined}
          aria-describedby={busyDescribedBy(disabled)}
          // Still the action of this screen while the app is busy, the fill simulation
          // runs or a date answer is pending, so the footer never flashes as primary.
          data-waiting={count > 0 && (disabled || !fillsReady || datesPending) ? "" : undefined}
          onClick={() => { if (!applyBlocked) apply(proposalOptions(items, selection, renames && normalizeNames, ambiguousDateOrder)); }}
        >
          {applyingLabel ?? applyLabel(count)}
        </button>
        {!recipeGoesFirst && <button type="button" className="prepare-proposal__link" aria-disabled={disabled || undefined} aria-describedby={busyDescribedBy(disabled)} onClick={() => { if (!disabled) { setMode("steps"); setStep(0); } }}>
          Personalizar paso a paso
        </button>}
        {canUndo && (
          <button type="button" className="secondary-action" aria-disabled={busy || undefined} aria-describedby={busyDescribedBy(busy)} onClick={() => { if (!busy) onUndo(); }}>
            Deshacer último cambio
          </button>
        )}
      </div>
    </section>
  );
  // The wrapper is always there: the list must not remount, and lose the focus, when the table leaves.
  return (
    <div className="prepare-board">
      {proposal}
      {showsSample && (
        <CleanedPreview
          sample={sample}
          updating={!previewReady}
          removed={first.find(({ change }) => change === "emptyColumns")?.columns}
          withoutRecipe={recipe !== null && recipeChecked}
        />
      )}
    </div>
  );
}
