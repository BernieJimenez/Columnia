import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { DatasetProfile, SafeCorrectionOptions, SafeCorrectionsPreview, SavedRecipe, TaskCleaning } from "../../bridge";
import { CleanedPreview } from "./CleanedPreview";
import { PrepareProposal } from "./PrepareProposal";
import type { ProposalItem } from "./proposalModel";
import type { TaskPlan } from "./taskPlan";

const items: ProposalItem[] = [
  { id: "duplicates", title: "Quitar 1 fila duplicada", hint: "Se conserva la primera.", examples: [] },
  {
    id: "impute",
    title: "Rellenar 3 nulos en 1 columna",
    hint: "Solo huecos pequeños.",
    columns: [{ name: "categoria", missing: 3, sentinels: 0 }],
    examples: [{ column: "categoria", before: null, after: "valor más frecuente · 3 celdas" }],
  },
];

function renderProposal(onPreview: (options: SafeCorrectionOptions) => Promise<SafeCorrectionsPreview>) {
  const onApply = vi.fn();
  render(
    <PrepareProposal
      items={items}
      columnCount={2}
      busy={false}
      canUndo={false}
      result={null}
      onApply={onApply}
      onPreview={onPreview}
      onUndo={vi.fn()}
      onDismissResult={vi.fn()}
    />,
  );
  return onApply;
}

afterEach(cleanup);

describe("PrepareProposal fill preview (RV17)", () => {
  it("announces the exact value and cells the engine will fill after the whole chain", async () => {
    let resolve!: (preview: SafeCorrectionsPreview) => void;
    const onPreview = vi.fn(() => new Promise<SafeCorrectionsPreview>((done) => { resolve = done; }));
    const onApply = renderProposal(onPreview);

    // The first simulation only feeds the example rows: nothing waits for it.
    expect(onPreview).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Aplicar 1 cambio" })).not.toHaveAttribute("aria-disabled");
    resolve({ removedRowCount: 1, imputedCellCount: 0, imputations: [], sample: { columns: [], rows: [] } });
    await waitFor(() => expect(screen.queryByText("Calculando el resultado…")).not.toBeInTheDocument());
    fireEvent.click(screen.getByLabelText("Rellenar 3 nulos en 1 columna"));

    expect(onPreview).toHaveBeenLastCalledWith(expect.objectContaining({
      removeDuplicates: true,
      imputeMissing: true,
      imputeColumns: ["categoria"],
    }));
    expect(screen.getByLabelText("Rellenar nulos: calculando cuántos…")).toBeChecked();
    const apply = screen.getByRole("button", { name: "Aplicar 2 cambios" });
    expect(apply).toHaveAttribute("aria-disabled", "true");
    // Still this screen's action: the footer must not take over as primary.
    expect(apply).toHaveAttribute("data-waiting");

    // The duplicate row held one of the gaps.
    resolve({ removedRowCount: 1, imputedCellCount: 2, imputations: [{ column: "categoria", value: "A", cellCount: 2 }], sample: { columns: [], rows: [] } });
    expect(await screen.findByLabelText("Rellenar 2 nulos en 1 columna")).toBeChecked();
    expect(apply).not.toHaveAttribute("aria-disabled");
    expect(apply).not.toHaveAttribute("data-waiting");

    fireEvent.click(screen.getByRole("button", { name: "Ver antes y después: Rellenar 2 nulos en 1 columna" }));
    expect(screen.getByText("A · 2 celdas")).toBeInTheDocument();

    fireEvent.click(apply);
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({ imputeColumns: ["categoria"] }), expect.anything());
  });

  it("while it applies, the primary says so in its own text and keeps its look (aria-busy, not a blocked outline)", () => {
    const onApply = vi.fn();
    const props = {
      items, columnCount: 2, canUndo: false, result: null, onApply,
      onUndo: vi.fn(), onDismissResult: vi.fn(),
    };
    const view = render(<PrepareProposal {...props} busy={false} />);
    const apply = screen.getByRole("button", { name: "Aplicar 1 cambio" });
    expect(apply).not.toHaveAttribute("aria-busy");

    view.rerender(<PrepareProposal {...props} busy applyingLabel="Aplicando la propuesta… 40 %" />);
    const working = screen.getByRole("button", { name: "Aplicando la propuesta… 40 %" });
    expect(working).toBe(apply);
    expect(working).toHaveAttribute("aria-busy", "true");
    expect(working).toHaveAttribute("aria-disabled", "true");
    expect(working).not.toBeDisabled();
    fireEvent.click(working);
    expect(onApply).not.toHaveBeenCalled();

    // Busy with something else: blocked, with its usual text.
    view.rerender(<PrepareProposal {...props} busy applyingLabel={null} />);
    expect(screen.getByRole("button", { name: "Aplicar 1 cambio" })).not.toHaveAttribute("aria-busy");
  });

  it("recomputes when another change of the chain is unchecked", async () => {
    const onPreview = vi.fn((options: SafeCorrectionOptions) => Promise.resolve({
      removedRowCount: options.removeDuplicates ? 1 : 0,
      imputedCellCount: options.removeDuplicates ? 2 : 3,
      imputations: [{ column: "categoria", value: "A", cellCount: options.removeDuplicates ? 2 : 3 }],
      sample: { columns: [], rows: [] },
    }));
    renderProposal(onPreview);

    fireEvent.click(screen.getByLabelText("Rellenar 3 nulos en 1 columna"));
    await screen.findByLabelText("Rellenar 2 nulos en 1 columna");
    fireEvent.click(screen.getByLabelText("Quitar 1 fila duplicada"));

    expect(await screen.findByLabelText("Rellenar 3 nulos en 1 columna")).toBeChecked();
    expect(onPreview).toHaveBeenLastCalledWith(expect.objectContaining({ removeDuplicates: false }));
  });

  it("falls back to the profile estimate when the simulation fails", async () => {
    renderProposal(vi.fn(() => Promise.reject(new Error("sin memoria"))));

    fireEvent.click(screen.getByLabelText("Rellenar 3 nulos en 1 columna"));

    expect(await screen.findByLabelText("Rellenar 3 nulos en 1 columna")).toBeChecked();
    expect(screen.getByRole("button", { name: "Aplicar 2 cambios" })).toBeEnabled();
  });
});

describe("PrepareProposal ambiguous dates (RV18)", () => {
  const dateItems: ProposalItem[] = [
    {
      id: "dates",
      title: "Convertir 1 columna a fecha",
      hint: "Todos sus valores son fechas.",
      dateColumns: [{ name: "alta", order: null, sample: "01/02/2024" }],
      examples: [],
    },
  ];

  it("asks once how to read the dates and sends the answer", () => {
    const onApply = vi.fn();
    render(
      <PrepareProposal items={dateItems} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={onApply} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );

    const apply = screen.getByRole("button", { name: "Elige un cambio" });
    expect(apply).toHaveAttribute("aria-disabled", "true");
    const question = screen.getByRole("group", { name: "¿Cómo se lee «01/02/2024»?" });
    fireEvent.click(within(question).getByLabelText("Día/mes: 2024-02-01"));

    expect(screen.getByLabelText("Convertir «alta» a fecha")).toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: "Ver antes y después: Convertir «alta» a fecha" }));
    expect(screen.getByText("2024-02-01", { selector: "strong" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 1 cambio" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      dateColumns: [{ column: "alta", order: "dmy" }],
    }), expect.anything());
  });
});

describe("PrepareProposal ambiguous dates in steps (FUN-F2-14)", () => {
  const dateItems: ProposalItem[] = [
    {
      id: "dates",
      title: "Convertir 1 columna a fecha",
      hint: "Todos sus valores son fechas.",
      dateColumns: [{ name: "alta", order: null, sample: "01/02/2024" }],
      examples: [],
    },
  ];

  it("asks the reading order in the dates step and does not apply until it is answered", () => {
    const onApply = vi.fn();
    render(
      <PrepareProposal items={dateItems} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={onApply} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    // One column: the question agrees with «Convertir 1 columna a fecha».
    expect(screen.getByRole("group", { name: "¿Convertimos a fecha la columna que solo tiene fechas?" })).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Sí, convertirla"));
    const question = screen.getByRole("group", { name: "¿Cómo se lee «01/02/2024»?" });

    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("button", { name: "Aplicar" })).toHaveAttribute("aria-disabled", "true");

    fireEvent.click(screen.getByRole("button", { name: "Atrás" }));
    expect(question).not.toBeInTheDocument();
    fireEvent.click(within(screen.getByRole("group", { name: "¿Cómo se lee «01/02/2024»?" })).getByLabelText("Mes/día: 2024-01-02"));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      dateColumns: [{ column: "alta", order: "mdy" }],
    }), expect.anything());
  });

  it("leaves the dates as text without asking when the step is declined", () => {
    render(
      <PrepareProposal items={dateItems} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    fireEvent.click(screen.getByLabelText("No, dejarla como texto"));
    expect(screen.queryByRole("group", { name: "¿Cómo se lee «01/02/2024»?" })).not.toBeInTheDocument();
  });
});

describe("PrepareProposal result", () => {
  function profileWith(nullCount: number, sentinelCount: number, rowCount: number) {
    return {
      rowCount,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [{ name: "estado", dataType: "String", nullCount, sentinelCount }],
    } as unknown as DatasetProfile;
  }

  it("counts «sin dato» markers as missing so converting them is not shown as a regression", () => {
    render(
      <PrepareProposal
        items={items}
        columnCount={1}
        busy={false}
        canUndo
        result={{
          before: profileWith(2, 5, 10),
          after: profileWith(6, 0, 9),
          changes: ["5 marcadores convertidos", "1 fila duplicada quitada"],
        }}
        onApply={vi.fn()}
        onUndo={vi.fn()}
        onDismissResult={vi.fn()}
      />,
    );

    const result = screen.getByRole("region", { name: "Listo: cambios aplicados" });
    expect(result).toHaveTextContent(/Nulos y marcadores «sin dato»\s*7 → 6/);
    expect(result).not.toHaveTextContent("Valores vacíos");
  });
});

describe("PrepareProposal duplicate count (FUN-12)", () => {
  it("counts the duplicates that trimming spaces creates, as the engine will remove them", async () => {
    const onPreview = vi.fn(async () => ({ removedRowCount: 3, imputedCellCount: 0, imputations: [], sample: { columns: [], rows: [] } }));
    render(
      <PrepareProposal
        items={[
          { id: "trim", title: "Recortar espacios en 3 celdas", hint: "Espacios al principio y al final.", examples: [] },
          { id: "duplicates", title: "Quitar 1 fila duplicada", hint: "Se conserva la primera.", examples: [] },
        ]}
        columnCount={2}
        busy={false}
        canUndo={false}
        result={null}
        onApply={vi.fn()}
        onPreview={onPreview}
        onUndo={vi.fn()}
        onDismissResult={vi.fn()}
      />,
    );

    expect(await screen.findByLabelText("Quitar 3 filas duplicadas")).toBeChecked();
    expect(onPreview).toHaveBeenCalledWith(expect.objectContaining({ trimText: true, removeDuplicates: true }));
  });
});

describe("PrepareProposal date count (FUN-24)", () => {
  const mixed: ProposalItem[] = [{
    id: "dates",
    title: "Convertir 3 columnas a fecha",
    hint: "Todos sus valores son fechas.",
    dateColumns: [
      { name: "alta", order: "iso", sample: "2024-01-05" },
      { name: "baja", order: "iso", sample: "2024-02-05" },
      { name: "pago", order: null, sample: "01/02/2024" },
    ],
    examples: [],
  }];

  it("counts only the columns it will convert and names the pending ones", () => {
    render(
      <PrepareProposal items={mixed} columnCount={3} busy={false} canUndo={false} result={null}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    expect(screen.getByLabelText("Convertir 2 columnas a fecha («pago» necesita que elijas el orden)")).toBeChecked();
    fireEvent.click(screen.getByLabelText("Mes/día: 2024-01-02"));
    expect(screen.getByLabelText("Convertir 3 columnas a fecha")).toBeChecked();
  });

  it("asks the order in step by step mode before applying", () => {
    const onApply = vi.fn();
    render(
      <PrepareProposal items={[{ ...mixed[0], dateColumns: [mixed[0].dateColumns![2]] }]} columnCount={1}
        busy={false} canUndo={false} result={null} onApply={onApply} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    fireEvent.click(screen.getByLabelText("Sí, convertirla"));
    const question = screen.getByRole("group", { name: "¿Cómo se lee «01/02/2024»?" });
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("button", { name: "Aplicar" })).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByRole("button", { name: "Atrás" }));
    fireEvent.click(within(screen.getByRole("group", { name: "¿Cómo se lee «01/02/2024»?" })).getByLabelText("Día/mes: 2024-02-01"));
    expect(question).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({ dateColumns: [{ column: "pago", order: "dmy" }] }), expect.anything());
  });
});

describe("PrepareProposal focus (ACC-17)", () => {
  it("moves the focus to the title of each new step instead of the page body", async () => {
    renderProposal(() => new Promise(() => undefined));
    expect(document.activeElement).toBe(document.body);
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    const firstStep = document.querySelector("#prepare-step-title");
    expect(document.activeElement).toBe(firstStep);
    const firstQuestion = firstStep?.textContent;
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(document.activeElement).toBe(document.querySelector("#prepare-step-title"));
    expect(document.activeElement?.textContent).not.toBe(firstQuestion);
  });

  it("asocia el motivo de ocupado a la propuesta solo mientras la app está ocupada (AUD-059)", () => {
    const props = { items, columnCount: 2, canUndo: false, result: null, onApply: vi.fn(), onUndo: vi.fn(), onDismissResult: vi.fn() };
    const { rerender } = render(<PrepareProposal {...props} busy />);
    const apply = screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ });
    expect(apply).toHaveAttribute("aria-describedby", "busy-reason");
    expect(screen.getByRole("button", { name: "Personalizar paso a paso" })).toHaveAttribute("aria-describedby", "busy-reason");
    expect(screen.getByLabelText("Quitar 1 fila duplicada")).toHaveAttribute("aria-describedby", expect.stringContaining("busy-reason"));
    rerender(<PrepareProposal {...props} busy={false} />);
    expect(screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ })).not.toHaveAttribute("aria-describedby");
    expect(screen.getByRole("button", { name: "Personalizar paso a paso" })).not.toHaveAttribute("aria-describedby");
    expect(screen.getByLabelText("Quitar 1 fila duplicada")).not.toHaveAttribute("aria-describedby");
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    rerender(<PrepareProposal {...props} busy />);
    expect(screen.getByRole("group", { name: /./ })).toHaveAttribute("aria-describedby", "busy-reason");
  });

  it("«Aplicar» ocupado es aria-disabled, no actúa y sigue recibiendo foco (AUD-059)", () => {
    const onApply = vi.fn();
    const props = { items, columnCount: 2, canUndo: false, result: null, onApply, onUndo: vi.fn(), onDismissResult: vi.fn() };
    const { rerender } = render(<PrepareProposal {...props} busy />);
    const apply = screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ });
    expect(apply).toHaveAttribute("aria-disabled", "true");
    expect(apply).not.toBeDisabled();
    apply.focus();
    expect(document.activeElement).toBe(apply);
    fireEvent.click(apply);
    expect(onApply).not.toHaveBeenCalled();
    // Same guard in the step by step flow.
    rerender(<PrepareProposal {...props} busy={false} />);
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    for (let step = 0; step < items.length; step += 1) fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    rerender(<PrepareProposal {...props} busy />);
    const last = screen.getByRole("button", { name: "Aplicar" });
    expect(last).toHaveAttribute("aria-disabled", "true");
    expect(last).toHaveAttribute("aria-describedby", "busy-reason");
    last.focus();
    expect(document.activeElement).toBe(last);
    fireEvent.click(last);
    expect(onApply).not.toHaveBeenCalled();
    rerender(<PrepareProposal {...props} busy={false} />);
    expect(screen.getByRole("button", { name: "Aplicar" })).not.toHaveAttribute("aria-describedby");
  });
});

describe("PrepareProposal result focus and actions", () => {
  const profile = {
    rowCount: 3, duplicateRowCount: 1, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [],
  } as unknown as DatasetProfile;
  const after = { ...profile, rowCount: 2, duplicateRowCount: 0 } as DatasetProfile;

  it("el encabezado del resultado toma el foco al aparecer, también tras volver a montarse", () => {
    render(
      <PrepareProposal items={[]} columnCount={1} busy={false} canUndo result={{ before: profile, after, changes: ["1 fila duplicada quitada"] }}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} onContinue={vi.fn()} />,
    );
    expect(screen.getByRole("heading", { name: "Listo: cambios aplicados" })).toHaveFocus();
  });

  it("tras aplicar, «Continuar a Entregar» es la primaria y «Ver qué más» una acción discreta", () => {
    const onContinue = vi.fn();
    const onDismissResult = vi.fn();
    const phase = (left: ProposalItem[]) => (
      <PrepareProposal items={left} columnCount={1} busy={false} canUndo result={{ before: profile, after, changes: [] }}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={onDismissResult} onContinue={onContinue} />
    );
    // With nothing left to propose, the way there led to an empty screen.
    const view = render(phase([]));
    expect(screen.queryByRole("button", { name: "Ver qué más se puede mejorar" })).not.toBeInTheDocument();
    view.rerender(phase(items.slice(1)));
    const next = screen.getByRole("button", { name: "Continuar a Entregar" });
    expect(next).toHaveClass("prepare-proposal__primary");
    const more = screen.getByRole("button", { name: "Ver qué más se puede mejorar" });
    expect(more).toHaveClass("prepare-proposal__link");
    expect(more).not.toHaveClass("prepare-proposal__primary");
    fireEvent.click(next);
    expect(onContinue).toHaveBeenCalledOnce();
    fireEvent.click(more);
    expect(onDismissResult).toHaveBeenCalledOnce();
  });

  it("«Deshacer estos cambios» ocupado sigue enfocable y no actúa", () => {
    const onUndo = vi.fn();
    render(
      <PrepareProposal items={[]} columnCount={1} busy canUndo result={{ before: profile, after, changes: [] }}
        onApply={vi.fn()} onUndo={onUndo} onDismissResult={vi.fn()} />,
    );
    const undo = screen.getByRole("button", { name: "Deshacer estos cambios" });
    expect(undo).toBeEnabled();
    expect(undo).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(undo);
    expect(onUndo).not.toHaveBeenCalled();
  });
});

describe("PrepareProposal vacía con nulos que decide la persona", () => {
  it("sin nada pendiente dice que los datos ya están limpios", () => {
    render(
      <PrepareProposal items={[]} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    expect(screen.getByRole("heading", { name: "Tus datos ya están limpios" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Ver nulos/ })).not.toBeInTheDocument();
  });

  it("dice cuántos nulos quedan y lleva a ellos en «Corregir columna por columna»", () => {
    const onShowNulls = vi.fn();
    render(
      <PrepareProposal items={[]} columnCount={3} busy={false} canUndo={false} result={null}
        unfilledNulls={{ count: 600990, columns: 3 }} onShowNulls={onShowNulls}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    expect(screen.getByRole("heading", { name: "Nada que corregir automáticamente" })).toBeInTheDocument();
    expect(screen.getByText(/que decides tú/)).toHaveTextContent(
      "Quedan 600.990 nulos en 3 columnas que decides tú.",
    );
    fireEvent.click(screen.getByRole("button", { name: "Ver nulos" }));
    expect(onShowNulls).toHaveBeenCalledOnce();
  });
});

describe("PrepareProposal cambios sin marcar", () => {
  it("dice por qué «Rellenar» viene sin marcar cuando propone más de lo que aplica", () => {
    render(
      <PrepareProposal items={items} columnCount={2} busy={false} canUndo={false} result={null}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    expect(screen.getByRole("heading", { name: "2 cosas por corregir" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Aplicar 1 cambio" })).toBeInTheDocument();
    expect(screen.getByText(/«Rellenar 3 nulos en 1 columna» viene sin marcar porque rellenar inventa valores/)).toBeInTheDocument();
  });

  it("las preguntas del paso a paso concuerdan en número con su pista", () => {
    render(
      <PrepareProposal items={items} columnCount={2} busy={false} canUndo={false} result={null}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    expect(screen.getByRole("group", { name: "¿Quitamos la fila duplicada?" })).toHaveTextContent("Quitar 1 fila duplicada.");
    expect(screen.getByLabelText("Sí, quitarla")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("group", { name: "¿Rellenamos los nulos?" })).toHaveTextContent("Rellenar 3 nulos en 1 columna.");
  });
});
describe("PrepareProposal filas", () => {
  const rows: ProposalItem[] = [
    { id: "trim", title: "Recortar espacios en 1 celda", hint: "Solo cambian esas celdas.", examples: [{ column: "nombre", before: " Ana", after: "Ana" }] },
    { id: "duplicates", title: "Quitar 1 fila duplicada", hint: "Se conserva la primera.", examples: [] },
    { id: "impute", title: "Rellenar 3 nulos en 1 columna", hint: "Solo huecos pequeños.", warning: "Inventa valores estimados.", examples: [] },
  ];

  it("cada fila despliega su antes y después, o su explicación, y la advertencia sigue a la vista", () => {
    render(<PrepareProposal items={rows} columnCount={2} busy={false} canUndo={false} result={null}
      onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "3 cosas por corregir" })).toBeInTheDocument();
    expect(screen.queryByText("Se conserva la primera.")).not.toBeInTheDocument();
    expect(screen.getByText("Inventa valores estimados.")).toBeVisible();
    const see = screen.getByRole("button", { name: "Ver antes y después: Recortar espacios en 1 celda" });
    expect(see).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(see);
    expect(screen.getByRole("region", { name: "Antes y después: Recortar espacios en 1 celda" })).toHaveTextContent("Ana");
    fireEvent.click(screen.getByRole("button", { name: "Ver antes y después: Quitar 1 fila duplicada" }));
    expect(screen.getByText("Se conserva la primera.")).toBeVisible();
  });

  it("con una sola cosa usa el singular", () => {
    render(<PrepareProposal items={[rows[1]!]} columnCount={2} busy={false} canUndo={false} result={null}
      onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "1 cosa por corregir" })).toBeInTheDocument();
  });
});

describe("«Así quedarán tus datos»", () => {
  const sample = {
    columns: [
      { name: "ciudad", beforeType: "str", afterType: "str" },
      { name: "total", beforeType: "str", afterType: "i64" },
    ],
    rows: [
      { rowNumber: 1, before: ["Cali", "4"], after: ["Cali", "4"] },
      { rowNumber: 7, before: [" Bogotá", "5"], after: ["Bogotá", "5"] },
      { rowNumber: 1200, before: ["N/A", "6"], after: [null, "6"] },
    ],
  };
  const answer = { removedRowCount: 0, imputedCellCount: 0, imputations: [], sample };

  it("enseña filas reales, marca las celdas que cambian y dice el valor de antes", async () => {
    renderProposal(() => Promise.resolve(answer));

    const table = await screen.findByRole("table");
    expect(screen.getByText(/3 filas de ejemplo/)).toBeInTheDocument();
    expect(within(table).getByRole("columnheader", { name: /total/ })).toHaveTextContent("Texto → Entero");
    const changed = table.querySelectorAll(".cleaned-preview__changed");
    expect(changed).toHaveLength(2);
    expect(changed[0]).toHaveTextContent("Bogotá (cambia; antes: « Bogotá»)");
    expect(changed[1]).toHaveTextContent("antes: «N/A»");
  });

  it("la vista previa corrige también los acentos mientras ese cambio esté marcado", async () => {
    const onPreview = vi.fn(async () => answer);
    render(
      <PrepareProposal
        items={[{ id: "encoding", title: "Corregir acentos rotos en 2 celdas", hint: "", examples: [], columns: [{ name: "ciudad", missing: 0, sentinels: 0 }] }, ...items]}
        columnCount={2}
        busy={false}
        canUndo={false}
        result={null}
        onApply={vi.fn()}
        onPreview={onPreview}
        onUndo={vi.fn()}
        onDismissResult={vi.fn()}
      />,
    );
    await waitFor(() => expect(onPreview).toHaveBeenLastCalledWith(expect.objectContaining({ fixEncoding: true })));
    expect(screen.queryByText(/sin corregir los acentos/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Corregir acentos rotos en 2 celdas"));
    await waitFor(() => expect(onPreview).toHaveBeenLastCalledWith(expect.not.objectContaining({ fixEncoding: true })));
  });

  it("la vista previa cuenta sin las filas de total mientras ese cambio esté marcado", async () => {
    const onPreview = vi.fn(async () => answer);
    render(
      <PrepareProposal
        items={[{ id: "totalRows", title: "Quitar 1 fila de total", hint: "", examples: [] }, ...items]}
        columnCount={2}
        busy={false}
        canUndo={false}
        result={null}
        onApply={vi.fn()}
        onPreview={onPreview}
        onUndo={vi.fn()}
        onDismissResult={vi.fn()}
      />,
    );
    await waitFor(() => expect(onPreview).toHaveBeenLastCalledWith(expect.objectContaining({ removeTotals: true })));
    fireEvent.click(screen.getByLabelText("Quitar 1 fila de total"));
    await waitFor(() => expect(onPreview).toHaveBeenLastCalledWith(expect.not.objectContaining({ removeTotals: true })));
  });

  it("simula de una en una: varios clics seguidos solo piden la última selección", async () => {
    const pending: Array<() => void> = [];
    const onPreview = vi.fn<(options: SafeCorrectionOptions) => Promise<SafeCorrectionsPreview>>(() => new Promise<SafeCorrectionsPreview>((done) => { pending.push(() => done(answer)); }));
    renderProposal(onPreview);
    const duplicates = screen.getByLabelText("Quitar 1 fila duplicada");
    fireEvent.click(duplicates);
    fireEvent.click(duplicates);
    fireEvent.click(duplicates);
    expect(onPreview).toHaveBeenCalledOnce();

    pending[0]?.();
    await waitFor(() => expect(onPreview).toHaveBeenCalledTimes(2));
    expect(onPreview).toHaveBeenLastCalledWith(expect.objectContaining({ removeDuplicates: false }));
    pending[1]?.();
    await waitFor(() => expect(screen.getByRole("region", { name: "Así quedarán tus datos" })).not.toHaveAttribute("aria-busy"));
    expect(onPreview).toHaveBeenCalledTimes(2);
  });

  it("sin simulación (archivo muy grande) no deja un hueco ni vuelve a montar la lista", async () => {
    let reject!: (reason: Error) => void;
    renderProposal(() => new Promise((_, fail) => { reject = fail; }));
    const checkbox = screen.getByLabelText("Quitar 1 fila duplicada");
    checkbox.focus();
    expect(screen.getByText("Calculando el resultado…")).toBeInTheDocument();

    reject(new Error("No disponible para archivos grandes."));
    await waitFor(() => expect(screen.queryByText("Así quedarán tus datos")).not.toBeInTheDocument());
    expect(checkbox).toHaveFocus();
  });
});

describe("números con algún texto", () => {
  const textNumbers: ProposalItem = {
    id: "textNumbers",
    title: "Convertir «cantidad» a número sin 4 textos",
    warning: "Textos como «ver nota» pasan a ser nulos.",
    hint: "Casi todos sus valores son números.",
    columns: [{ name: "cantidad", missing: 0, sentinels: 0 }],
    examples: [{ column: "cantidad", before: "ver nota", after: null, cells: "4 celdas" }],
  };

  it("viene sin marcar, enseña el texto que pasa a nulo y envía la columna al marcarla", () => {
    const onApply = vi.fn();
    render(
      <PrepareProposal items={[textNumbers]} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={onApply} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    const box = screen.getByRole("checkbox", { name: textNumbers.title });
    expect(box).not.toBeChecked();
    expect(screen.getByText(textNumbers.warning!)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: `Ver antes y después: ${textNumbers.title}` }));
    const [, row] = within(screen.getByRole("table")).getAllByRole("row");
    expect(row).toHaveTextContent("ver nota");
    expect(row).toHaveTextContent(/valor ausente · 4 celdas/);

    fireEvent.click(box);
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 1 cambio" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({ nullifyColumns: ["cantidad"] }), expect.anything());
  });
});

describe("unir valores escritos de otra forma", () => {
  const spellings = Array.from({ length: 12 }, (_, index) => ({ from: `ciudad ${index}`, to: `Ciudad ${index}` }));
  const variants: ProposalItem = {
    id: "variants",
    title: "Unir 12 valores escritos de otra forma en «ciudad»",
    warning: "«ciudad 0» pasa a «Ciudad 0», y 11 grupos más en «Ver».",
    hint: "Queda la forma más repetida.",
    merges: [{ column: "ciudad", replacements: spellings }],
    examples: spellings.map(({ from, to }) => ({ column: "ciudad", before: from, after: `${to} · 1 celda` })),
  };

  it("viene sin marcar, enseña todos los valores y solo los envía al marcarla", () => {
    const onApply = vi.fn();
    render(
      <PrepareProposal items={[variants]} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={onApply} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    const box = screen.getByRole("checkbox", { name: variants.title });
    expect(box).not.toBeChecked();
    expect(screen.getByText(variants.warning!)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: `Ver antes y después: ${variants.title}` }));
    // The person decides on this list: no row is left out.
    expect(within(screen.getByRole("table")).getAllByRole("row")).toHaveLength(13);

    fireEvent.click(box);
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 1 cambio" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({ mergeValues: variants.merges, trimText: false }), expect.anything());
  });

  it("paso a paso enseña la misma lista", () => {
    render(
      <PrepareProposal items={[variants]} columnCount={1} busy={false} canUndo={false} result={null}
        onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    expect(screen.getByRole("radio", { name: "No, pueden ser valores distintos" })).toBeChecked();
    expect(within(screen.getByRole("table")).getAllByRole("row")).toHaveLength(13);
  });
});

describe("«Ver» completo", () => {
  const props = {
    columnCount: 12, busy: false, canUndo: false, result: null,
    onApply: vi.fn(), onUndo: vi.fn(), onDismissResult: vi.fn(),
  };

  it("names every column a cut list leaves out", () => {
    const names = Array.from({ length: 11 }, (_, index) => `col${index + 1}`);
    render(<PrepareProposal {...props} items={[{
      id: "types", title: "Convertir 11 columnas a número", hint: "Todos son números.",
      columns: names.map((name) => ({ name, missing: 0, sentinels: 0 })),
      examples: names.map((column) => ({ column, before: "Texto", after: "Entero" })),
    }]} />);
    fireEvent.click(screen.getByRole("button", { name: "Ver antes y después: Convertir 11 columnas a número" }));
    expect(screen.getByText(/columnas más/)).toHaveTextContent("y 3 columnas más: col9, col10, col11.");
  });

  it("reads the repeated rows once, when «Ver» opens", async () => {
    const onDuplicateExamples = vi.fn(async () => ({ columns: ["producto"], rows: [{ values: ["Lámpara"], count: 3 }] }));
    render(<PrepareProposal {...props} onDuplicateExamples={onDuplicateExamples} items={[
      { id: "duplicates", title: "Quitar 2 filas duplicadas", hint: "Se conserva la primera.", optIn: "pueden ser reales", examples: [] },
    ]} />);
    expect(onDuplicateExamples).not.toHaveBeenCalled();
    const open = screen.getByRole("button", { name: "Ver antes y después: Quitar 2 filas duplicadas" });
    fireEvent.click(open);
    expect(await screen.findByText("Lámpara")).toBeInTheDocument();
    expect(screen.getByRole("rowheader", { name: "3" })).toBeInTheDocument();
    fireEvent.click(open);
    fireEvent.click(open);
    expect(onDuplicateExamples).toHaveBeenCalledOnce();
  });
});

describe("«Así quedarán tus datos» with a computed column", () => {
  it("marks it as new instead of comparing it with a null", () => {
    render(<CleanedPreview updating={false} sample={{
      columns: [{ name: "Importe", beforeType: "", afterType: "f64" }],
      rows: [{ rowNumber: 1, before: [null], after: ["15.3"] }],
    }} />);
    expect(screen.getByText("Nueva")).toBeInTheDocument();
    expect(screen.getByRole("cell")).toHaveTextContent("(cambia; columna nueva)");
    expect(screen.getByRole("cell")).toHaveAttribute("title", "Columna nueva");
  });
});

describe("repetir una tarea", () => {
  const recipe: SavedRecipe = {
    version: 2,
    name: "Cierre",
    savedAt: "2026-12-30T10:00:00Z",
    recipe: {
      renames: [{ from: "id", to: "codigo" }], casts: [], dateParses: [],
      filters: [{ column: "estado", operator: "eq", value: "Pagada" }],
      calculatedColumn: null, findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
      outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
    },
  };
  const cleaning: TaskCleaning = {
    accepted: [{ change: "impute", columns: ["categoria"] }],
    declined: ["duplicates"],
    dateOrders: [],
    normalizeColumnNames: false,
    recipeFirst: false,
  };

  function renderTask(task: TaskPlan, extra: Partial<Parameters<typeof PrepareProposal>[0]> = {}) {
    const onApply = vi.fn();
    render(
      <PrepareProposal items={items} columnCount={2} busy={false} canUndo={false} result={null}
        onApply={onApply} onUndo={vi.fn()} onDismissResult={vi.fn()} task={task} {...extra} />,
    );
    return onApply;
  }

  it("trae marcado lo que aceptaste y sin marcar lo que rechazaste, y no aplica nada sin un clic", () => {
    const onApply = renderTask({ name: "Ventas", cleaning, recipe: null });
    expect(screen.getByText("Marcado como en la tarea «Ventas».")).toBeInTheDocument();
    expect(screen.getByLabelText("Rellenar 3 nulos en 1 columna")).toBeChecked();
    expect(screen.getByLabelText("Quitar 1 fila duplicada")).not.toBeChecked();
    expect(onApply).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 1 cambio" }));
    expect(onApply).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ imputeMissing: true, removeDuplicates: false }),
      { cleaning: {
        accepted: [{ change: "impute", columns: ["categoria"] }], declined: ["duplicates"], dateOrders: [], normalizeColumnNames: false,
      } },
    );
  });

  it("no marca un cambio que inventa valores si toca una columna donde no lo aceptaste", () => {
    renderTask({ name: "Ventas", cleaning: { ...cleaning, accepted: [{ change: "impute", columns: ["otra"] }] }, recipe: null });
    expect(screen.getByLabelText("Rellenar 3 nulos en 1 columna")).not.toBeChecked();
  });

  it("la receta es un cambio más: dice qué hace, se puede quitar y se aplica con el mismo botón", () => {
    const onOpenRecipe = vi.fn();
    const onApply = renderTask({ name: "Ventas", cleaning, recipe }, { onOpenRecipe });
    const row = screen.getByLabelText("Aplicar la receta «Cierre»");
    expect(row).toBeChecked();
    expect(screen.getByText("Renombra 1 columna y quita las filas que no cumplen un filtro.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Abrir la receta «Cierre»" }));
    expect(onOpenRecipe).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 2 cambios" }));
    expect(onApply).toHaveBeenLastCalledWith(expect.anything(), { cleaning: expect.objectContaining({ declined: ["duplicates"] }), recipe });
    fireEvent.click(row);
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 1 cambio" }));
    expect(onApply).toHaveBeenLastCalledWith(expect.anything(), { cleaning: expect.objectContaining({ declined: ["duplicates"] }) });
  });

  it("si la receta iba primero, la limpieza espera a su resultado", () => {
    const onApply = renderTask({ name: "Ventas", cleaning: { ...cleaning, recipeFirst: true }, recipe });
    expect(screen.queryByLabelText("Rellenar 3 nulos en 1 columna")).not.toBeInTheDocument();
    expect(screen.getByText(/Después verás el resto de la limpieza/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 1 cambio" }));
    expect(onApply).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ imputeMissing: false }), { cleaning: expect.objectContaining({ accepted: [], declined: [] }), recipe });
    // Without the recipe the cleaning does not wait for it.
    fireEvent.click(screen.getByLabelText("Aplicar la receta «Cierre»"));
    expect(screen.getByLabelText("Rellenar 3 nulos en 1 columna")).toBeChecked();
  });

  it("enseña los nombres por normalizar solo si la tarea los normalizó y queda alguno", () => {
    const named = { ...cleaning, normalizeColumnNames: true };
    const onApply = renderTask({ name: "Ventas", cleaning: named, recipe: null }, { renameCount: 3 });
    expect(screen.getByLabelText("Normalizar 3 nombres de columna")).toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar 2 cambios" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({ normalizeColumnNames: true }), expect.anything());
    cleanup();
    renderTask({ name: "Ventas", cleaning: named, recipe: null }, { renameCount: 0 });
    expect(screen.queryByLabelText(/Normalizar/)).not.toBeInTheDocument();
  });

  it("tras aplicar sigue solo con lo nuevo, no con lo que se dejó sin marcar", () => {
    const profile = { rowCount: 1, duplicateRowCount: 0, duplicatePercentage: 0, columns: [] } as unknown as DatasetProfile;
    const types: ProposalItem = {
      id: "types", title: "Convertir «monto» a número", hint: "", examples: [], columns: [{ name: "monto", missing: 0, sentinels: 0 }],
    };
    const finish = (declined: ProposalItem["id"][]) => render(<PrepareProposal
      items={[types]} columnCount={2} busy={false} canUndo onApply={vi.fn()} onUndo={vi.fn()} onDismissResult={vi.fn()} onContinue={vi.fn()}
      result={{ before: profile, after: profile, changes: ["2 celdas con espacios recortados"], declined }}
    />);
    finish(["types"]);
    expect(screen.queryByRole("button", { name: "Seguir limpiando" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Continuar a Entregar" })).toHaveClass("prepare-proposal__primary");
    cleanup();
    finish([]);
    expect(screen.getByRole("button", { name: "Seguir limpiando" })).toHaveClass("prepare-proposal__primary");
  });

  it("tras aplicar avisa si a la tarea le queda algo, antes de ir a Entregar", () => {
    const profile = { rowCount: 1, duplicateRowCount: 0, duplicatePercentage: 0, columns: [] } as unknown as DatasetProfile;
    const onDismissResult = vi.fn();
    renderTask({ name: "Ventas", cleaning, recipe: null }, {
      result: { before: profile, after: profile, changes: [] }, onDismissResult, onContinue: vi.fn(),
    });
    fireEvent.click(screen.getByRole("button", { name: "Seguir limpiando" }));
    expect(onDismissResult).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Continuar a Entregar" })).toHaveClass("secondary-action");
  });

  it("paso a paso también pregunta por la receta", () => {
    const onApply = renderTask({ name: "Ventas", cleaning, recipe });
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    expect(screen.getByText("Paso 1 de 4")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("group", { name: "¿Aplicamos la receta «Cierre»?" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: "No, por ahora" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.anything(), { cleaning: expect.objectContaining({ declined: ["duplicates"] }) });
  });
});
