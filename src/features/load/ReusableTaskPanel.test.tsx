import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  ReusableTask,
  ReusableTaskSchemaCompatibility,
  ReusableTaskSummary,
} from "../../bridge";
import { ReusableTaskPanel } from "./ReusableTaskPanel";

const bridge = vi.hoisted(() => ({
  checkReusableTaskSchema: vi.fn(),
  deleteReusableTask: vi.fn(),
  listReusableTasks: vi.fn(),
  openReusableTask: vi.fn(),
  saveReusableTask: vi.fn(),
}));

vi.mock("../../bridge", () => bridge);

afterEach(cleanup);

const schema = [{ name: "id", dataType: "Int64" }];

const savedTask: ReusableTask = {
  version: 1,
  name: "Cierre mensual",
  importProfile: {
    version: 1,
    format: "csv",
    schema: [{ name: "id", dataType: "Int64" }],
  },
  recipe: null,
  qualityRules: [{ column: "id", kind: "not_null", maxInvalid: 0 }],
  outputFormat: "csv",
  privacyMode: "mask",
};

const taskWithConversionPolicy: ReusableTask = {
  ...savedTask,
  recipe: {
    version: 1,
    name: "Normalizar importes",
    savedAt: "2026-09-01T10:00:00Z",
    recipe: {
      renames: [],
      casts: [{ column: "id", target: "integer" }],
      dateParses: [],
      filters: [],
      calculatedColumn: null,
      findReplace: null,
      keepColumns: null,
      splitColumn: null,
      mergeColumns: null,
      outlierTreatments: [],
      groupSummary: null,
      contactNormalizations: [],
      textExtractions: [],
    },
  },
  exceptionPolicy: {
    version: 1,
    baseline: "lexical",
    schema,
    conversions: [{ kind: "cast", column: "id", target: "integer", onInvalid: "review" }],
  },
};

const taskSummary: ReusableTaskSummary = {
  id: "task-1",
  name: savedTask.name,
  createdAt: "2026-09-01T10:00:00Z",
  updatedAt: "2026-09-01T10:00:00Z",
  inputColumnCount: 1,
  hasRecipe: false,
  qualityRuleCount: 1,
  outputFormat: "csv",
};

const readyCompatibility: ReusableTaskSchemaCompatibility = {
  status: "ready",
  missingColumns: [],
  addedColumns: [],
  changedTypes: [],
  orderChanged: false,
};

const draft: Omit<ReusableTask, "name"> = {
  version: 1,
  importProfile: savedTask.importProfile,
  recipe: null,
  qualityRules: savedTask.qualityRules,
  outputFormat: "csv",
  privacyMode: "mask",
};

beforeEach(() => {
  vi.clearAllMocks();
  bridge.listReusableTasks.mockResolvedValue([taskSummary]);
  bridge.openReusableTask.mockResolvedValue(savedTask);
  bridge.checkReusableTaskSchema.mockResolvedValue(readyCompatibility);
  bridge.saveReusableTask.mockResolvedValue({ ...taskSummary, id: "task-2", name: "Cierre semanal" });
});

describe("ReusableTaskPanel", () => {
  it("no aparece mientras lee el catálogo ni cuando está vacío", async () => {
    let answer!: (tasks: never[]) => void;
    bridge.listReusableTasks.mockReturnValue(new Promise((resolve) => { answer = resolve; }));
    render(<ReusableTaskPanel connected blocked={false} schema={null} draft={null} onApply={vi.fn()} />);
    expect(screen.queryByText("Reutilizar una tarea")).not.toBeInTheDocument();
    await act(async () => answer([]));
    expect(screen.queryByText("Reutilizar una tarea")).not.toBeInTheDocument();
  });

  it("muestra las conversiones guardadas como borrador y conserva la confirmación existente", async () => {
    bridge.openReusableTask.mockResolvedValue(taskWithConversionPolicy);
    const onApply = vi.fn();
    render(
      <ReusableTaskPanel
        connected
        blocked={false}
        schema={schema}
        draft={draft}
        onApply={onApply}
      />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });

    expect(await screen.findByText(/1 decisión sobre valores que no se pueden convertir/)).toBeInTheDocument();
    expect(screen.getByText(/La decisión se guarda con la tarea/)).toBeInTheDocument();
    const apply = screen.getByRole("button", { name: "Aplicar al archivo actual" });
    await waitFor(() => expect(apply).not.toHaveAttribute("aria-disabled"));
    fireEvent.click(apply);
    await waitFor(() => expect(onApply).toHaveBeenCalledWith(taskWithConversionPolicy));
  });

  it("guarda la acción elegida para valores no interpretables antes de aplicar la tarea", async () => {
    bridge.openReusableTask.mockResolvedValue(taskWithConversionPolicy);
    const onApply = vi.fn();
    render(
      <ReusableTaskPanel
        connected
        blocked={false}
        schema={schema}
        draft={draft}
        onApply={onApply}
      />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });

    expect(await screen.findByRole("status")).toHaveTextContent("El esquema es compatible");
    fireEvent.change(screen.getByLabelText("Valores no interpretables en id"), { target: { value: "excludeRow" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar al archivo actual" }));

    await waitFor(() => expect(bridge.saveReusableTask).toHaveBeenCalledWith(
      taskSummary.id,
      expect.objectContaining({
        exceptionPolicy: expect.objectContaining({
          conversions: [{ kind: "cast", column: "id", target: "integer", onInvalid: "excludeRow" }],
        }),
      }),
    ));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      exceptionPolicy: expect.objectContaining({
        conversions: [{ kind: "cast", column: "id", target: "integer", onInvalid: "excludeRow" }],
      }),
    }));
  });

  it("permanece plegado y revisa una tarea antes de permitir su uso en el dataset actual", async () => {
    const onApply = vi.fn();
    render(
      <ReusableTaskPanel
        connected
        blocked={false}
        schema={schema}
        draft={draft}
        onApply={onApply}
      />,
    );

    const disclosure = screen.getByText("Reutilizar una tarea").closest("details");
    expect(disclosure?.open).toBe(false);
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));

    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });
    const apply = screen.getByRole("button", { name: "Aplicar al archivo actual" });
    expect(apply).toHaveAttribute("aria-disabled", "true");

    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("El esquema es compatible"));
    expect(bridge.openReusableTask).toHaveBeenCalledWith(taskSummary.id);
    expect(bridge.checkReusableTaskSchema).toHaveBeenCalledWith(taskSummary.id, schema);
    expect(apply).not.toHaveAttribute("aria-disabled");

    fireEvent.click(apply);
    await waitFor(() => expect(onApply).toHaveBeenCalledWith(savedTask));
  });

  it("muestra diferencias y bloquea la aplicación si el esquema requiere revisión", async () => {
    bridge.checkReusableTaskSchema.mockResolvedValue({
      status: "review_required",
      missingColumns: ["id"],
      addedColumns: ["customer"],
      changedTypes: [{ column: "amount", expected: "Float64", actual: "String" }],
      orderChanged: true,
    } satisfies ReusableTaskSchemaCompatibility);
    const onApply = vi.fn();
    render(
      <ReusableTaskPanel
        connected
        blocked={false}
        schema={schema}
        draft={draft}
        onApply={onApply}
      />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });

    const mismatch = await screen.findByRole("alert");
    expect(mismatch).toHaveTextContent("El esquema cambió");
    expect(mismatch).toHaveTextContent("Falta la columna “id”.");
    expect(mismatch).toHaveTextContent("“amount” cambió de Float64 a String.");
    expect(mismatch).toHaveTextContent("Cambió el orden de las columnas.");
    expect(screen.getByRole("button", { name: "Aplicar al archivo actual" })).toHaveAttribute("aria-disabled", "true");
    expect(onApply).not.toHaveBeenCalled();
  });

  it("permite preparar una tarea sin esquema para que su perfil gobierne la próxima importación", async () => {
    const onPrepareImport = vi.fn();
    render(
      <ReusableTaskPanel
        connected
        blocked={false}
        schema={null}
        draft={draft}
        onApply={vi.fn()}
        onPrepareImport={onPrepareImport}
      />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });

    expect(await screen.findByRole("status")).toHaveTextContent("Abre un archivo para comprobar su esquema");
    expect(bridge.openReusableTask).toHaveBeenCalledWith(taskSummary.id);
    expect(bridge.checkReusableTaskSchema).not.toHaveBeenCalled();
    expect(screen.getByText("Configuración que se reutilizará")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Usar en la próxima importación" })).not.toHaveAttribute("aria-disabled");

    fireEvent.click(screen.getByRole("button", { name: "Usar en la próxima importación" }));
    await waitFor(() => expect(onPrepareImport).toHaveBeenCalledWith(taskSummary.id, savedTask));
  });

  it("abre y prepara inmediatamente la configuración que acaba de guardar", async () => {
    const onPrepareImport = vi.fn();
    const onApply = vi.fn();
    render(
      <ReusableTaskPanel
        connected
        blocked={false}
        schema={schema}
        draft={draft}
        onApply={onApply}
        onPrepareImport={onPrepareImport}
      />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Guardar la configuración actual como tarea"), {
      target: { value: "  Cierre semanal  " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Guardar" }));

    expect(bridge.saveReusableTask).toHaveBeenCalledWith(null, { ...draft, name: "Cierre semanal" });
    expect(await screen.findByText("Tarea “Cierre semanal” guardada en este equipo.")).toHaveAttribute(
      "role",
      "status",
    );
    expect(screen.getByText("Configuración que se reutilizará")).toBeInTheDocument();
    expect(await screen.findByText("El esquema es compatible. Puedes aplicar la configuración guardada."))
      .toBeInTheDocument();
    expect(bridge.checkReusableTaskSchema).toHaveBeenCalledWith("task-2", schema);
    const apply = screen.getByRole("button", { name: "Aplicar al archivo actual" });
    expect(apply).not.toHaveAttribute("aria-disabled");
    fireEvent.click(apply);
    await waitFor(() => expect(onApply).toHaveBeenCalledWith({ ...draft, name: "Cierre semanal" }));

    expect(screen.getByRole("button", { name: "Usar en la próxima importación" })).not.toHaveAttribute("aria-disabled");
    fireEvent.click(screen.getByRole("button", { name: "Usar en la próxima importación" }));

    await waitFor(() => expect(onPrepareImport).toHaveBeenCalledWith("task-2", { ...draft, name: "Cierre semanal" }));
  });

  it("borra una tarea tras confirmarlo y la quita de la lista (PROD-07)", async () => {
    bridge.deleteReusableTask.mockResolvedValue(undefined);
    render(<ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={vi.fn()} />);
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("El esquema es compatible"));

    fireEvent.click(screen.getByRole("button", { name: "Eliminar tarea" }));
    const confirmation = screen.getByRole("group", { name: /¿Eliminar «Cierre mensual»\?/ });
    expect(confirmation).toHaveTextContent("no se puede deshacer");
    expect(screen.getByRole("button", { name: "Conservar" })).toHaveFocus();
    expect(bridge.deleteReusableTask).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar definitivamente" }));

    await waitFor(() => expect(bridge.deleteReusableTask).toHaveBeenCalledWith(taskSummary.id));
    expect(await screen.findByText("Se eliminó la tarea «Cierre mensual».")).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "Cierre mensual" })).not.toBeInTheDocument();
  });

  it("Esc y «Conservar» cancelan la confirmación y devuelven el foco a «Eliminar tarea»", async () => {
    render(<ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={vi.fn()} />);
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("El esquema es compatible"));

    fireEvent.click(screen.getByRole("button", { name: "Eliminar tarea" }));
    fireEvent.keyDown(screen.getByRole("button", { name: "Conservar" }), { key: "Escape" });
    expect(screen.queryByRole("group", { name: /¿Eliminar/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Eliminar tarea" })).toHaveFocus();

    fireEvent.click(screen.getByRole("button", { name: "Eliminar tarea" }));
    fireEvent.click(screen.getByRole("button", { name: "Conservar" }));
    expect(screen.getByRole("button", { name: "Eliminar tarea" })).toHaveFocus();
    expect(bridge.deleteReusableTask).not.toHaveBeenCalled();
  });

  it("el resumen dice cuántas tareas hay cuando el catálogo está listo", async () => {
    const { unmount } = render(<ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={vi.fn()} />);
    expect(await screen.findByText("1 tarea guardada")).toBeInTheDocument();
    unmount();
    bridge.listReusableTasks.mockResolvedValue([]);
    render(<ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={vi.fn()} />);
    expect(await screen.findByText("Ninguna tarea guardada")).toBeInTheDocument();
  });

  it("sin tareas ni dataset no ocupa sitio; con dataset permite guardar la primera", async () => {
    bridge.listReusableTasks.mockResolvedValue([]);
    const { container, unmount } = render(<ReusableTaskPanel connected blocked={false} schema={null} draft={null} onApply={vi.fn()} />);
    await waitFor(() => expect(container).toBeEmptyDOMElement());
    unmount();

    render(<ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={vi.fn()} />);
    fireEvent.click(await screen.findByText("Reutilizar una tarea"));
    expect(await screen.findByLabelText("Guardar la configuración actual como tarea")).toBeInTheDocument();
  });

  it("ve la privacidad de la tarea en palabras (TXT-04)", async () => {
    render(<ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={vi.fn()} />);
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });
    expect(await screen.findByText(/columnas personales enmascaradas/)).toBeInTheDocument();
    expect(screen.queryByText(/privacidad mask/)).not.toBeInTheDocument();
  });

  it("bloquea los controles de tarea mientras el flujo externo está ocupado", async () => {
    render(
      <ReusableTaskPanel
        connected
        blocked
        schema={schema}
        draft={draft}
        onApply={vi.fn()}
      />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    expect(screen.getByLabelText("Tarea guardada")).toBeDisabled();
    expect(screen.getByRole("button", { name: "Guardar" })).toBeDisabled();
    expect(bridge.openReusableTask).not.toHaveBeenCalled();
    expect(bridge.saveReusableTask).not.toHaveBeenCalled();
  });

  it("asocia el motivo de ocupado a los controles de tarea solo mientras están bloqueados (AUD-059)", async () => {
    const renderPanel = (blocked: boolean) => render(
      <ReusableTaskPanel connected blocked={blocked} schema={schema} draft={draft} onApply={vi.fn()} />,
    );
    renderPanel(true);
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    expect(screen.getByLabelText("Tarea guardada")).toHaveAttribute("aria-describedby", "busy-reason");
    expect(screen.getByRole("button", { name: "Guardar" })).toHaveAttribute("aria-describedby", "busy-reason");
    expect(screen.getByRole("textbox", { name: "Guardar la configuración actual como tarea" }).getAttribute("aria-describedby"))
      .toBe("reusable-task-name-help busy-reason");
    cleanup();

    renderPanel(false);
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledTimes(2));
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    expect(screen.getByLabelText("Tarea guardada")).not.toHaveAttribute("aria-describedby");
    expect(screen.getByRole("button", { name: "Guardar" })).not.toHaveAttribute("aria-describedby");
  });

  it("los botones principales de la tarea siguen enfocables y no actúan mientras está ocupado (AUD-059)", async () => {
    const onApply = vi.fn();
    const onPrepareImport = vi.fn();
    const { rerender } = render(
      <ReusableTaskPanel connected blocked={false} schema={schema} draft={draft} onApply={onApply} onPrepareImport={onPrepareImport} />,
    );
    await waitFor(() => expect(bridge.listReusableTasks).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });
    const apply = await screen.findByRole("button", { name: "Aplicar al archivo actual" });
    await waitFor(() => expect(apply).not.toHaveAttribute("aria-disabled"));
    rerender(
      <ReusableTaskPanel connected blocked schema={schema} draft={draft} onApply={onApply} onPrepareImport={onPrepareImport} />,
    );
    const prepare = screen.getByRole("button", { name: "Usar en la próxima importación" });
    for (const button of [apply, prepare]) {
      expect(button).toHaveAttribute("aria-disabled", "true");
      expect(button).toHaveAttribute("aria-describedby", "busy-reason");
      expect(button).not.toBeDisabled();
      fireEvent.click(button);
    }
    expect(onApply).not.toHaveBeenCalled();
    expect(onPrepareImport).not.toHaveBeenCalled();
  });
});

describe("lo que guarda una tarea", () => {
  it("dice qué se guarda y qué cambios no se repetirán", async () => {
    bridge.listReusableTasks.mockResolvedValue([]);
    const { name: _name, ...current } = savedTask;
    const panel = (extra: Partial<Parameters<typeof ReusableTaskPanel>[0]>) => (
      <ReusableTaskPanel connected blocked={false} schema={schema} draft={current} onApply={vi.fn()} {...extra} />
    );
    const view = render(panel({}));
    expect(await screen.findByText("Se guardan la lectura, las reglas y el formato de salida.")).toBeInTheDocument();
    expect(screen.queryByText(/no se repetirá/)).not.toBeInTheDocument();
    view.rerender(panel({
      draft: {
        ...current,
        reportDesign: { template: "summary", metric: { kind: "rows" }, date: null, categories: [], otherMetrics: [], tableColumns: [], title: null, palette: "green" },
      },
      steps: [
        { kind: "cleaning", entryId: null, undone: false, decision: {
          accepted: [{ change: "trim", columns: [] }, { change: "types", columns: ["id"] }], declined: [], dateOrders: [], normalizeColumnNames: false,
        } },
        { kind: "other", entryId: null, undone: false, label: "Eliminar columnas vacías" },
      ],
    }));
    expect(screen.getByText("Se guardan la lectura, 2 cambios de la propuesta, las reglas, el formato de salida y el informe de Power BI.")).toBeInTheDocument();
    expect(screen.getByText("Este cambio no se repetirá: «Eliminar columnas vacías».")).toBeInTheDocument();
  });
});
