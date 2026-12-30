import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { localeText } from "../../test/localeText";

import type { DatasetSourceInspection } from "../../bridge";
import type { SampleDatasetDescriptor } from "../../bridge";
import { LoadPhase } from "./LoadPhase";
import {
  completeDelimitedHeaderReview,
  completeSchemaPreview,
  delimitedHeaderInspection,
  directLoadInspection,
  LEGACY_ENCODING_PREFIX,
  workbookInspection,
} from "./loadModel";
import type { RecentDataset } from "./recentFilesModel";

afterEach(cleanup);

const workbook: DatasetSourceInspection = {
  selectionId: "opaque-selection",
  fileName: "libro.xlsx",
  fileSizeBytes: 2048,
  format: "excel",
  isCompressedContainer: true,
  defaultSheetId: "sheet-1",
  sheets: [
    { id: "sheet-1", name: "Enero", hidden: false, mergedCellCount: 0 },
    { id: "sheet-2", name: "Febrero", hidden: false, mergedCellCount: 0 },
  ],
  resourceEstimate: {
    processingPath: "inMemory",
    estimatedMaterializationRamBytes: 256 * 1024 * 1024 + 8192,
    estimatedTemporaryDiskBytes: 2048,
  },
};

const recentDataset: RecentDataset = {
  id: "recent-ventas",
  fileName: "ventas.csv",
  format: "csv",
  lastOpenedAt: 1_724_640_000_000,
};

const delimitedSource: DatasetSourceInspection = {
  ...workbook,
  selectionId: "csv-selection",
  fileName: "ventas.csv",
  format: "csv",
  fileSizeBytes: 128,
  isCompressedContainer: false,
  defaultSheetId: null,
  sheets: [],
};

const delimitedHeaderReview = {
  delimiter: ";",
  firstRow: {
    headerMode: "firstRow" as const,
    columns: [{ name: "id", dataType: "String" }],
    rows: [["1"]],
    includesFirstRow: false,
    sampleTruncated: false,
  },
  generated: {
    headerMode: "generated" as const,
    columns: [{ name: "column_1", dataType: "String" }],
    rows: [["id"], ["1"]],
    includesFirstRow: true,
    sampleTruncated: false,
  },
};

function loadPhaseProps(overrides: Partial<React.ComponentProps<typeof LoadPhase>> = {}) {
  return {
    runtime: { kind: "connected" as const },
    datasetStatus: { kind: "empty" as const },
    inspection: { kind: "idle" as const },
    recentDatasets: [],
    onSelect: () => undefined,
    onSelectRecent: () => undefined,
    onClearRecent: () => undefined,
    onRemoveRecent: () => undefined,
    onSheetAction: () => undefined,
    onCancelLoad: () => undefined,
    ...overrides,
  };
}

describe("LoadPhase", () => {
  it("organiza Cargar por fuentes y muestra solo el panel de la elegida", () => {
    render(
      <LoadPhase
        {...loadPhaseProps({
          children: <p>Contenido de proyectos</p>,
          databaseImportPanel: <p>Panel de SQL Server</p>,
          sampleDatasets: [{ id: "quality", name: "Clientes", format: "csv", description: "Nulos." }],
        })}
      />,
    );

    const sources = screen.getByRole("group", { name: "¿De dónde vienen los datos?" });
    expect(within(sources).getAllByRole("radio").map((radio) => radio.getAttribute("value")))
      .toEqual(["file", "database", "project"]);
    const samples = screen.getByText("Datos de ejemplo").closest("details");
    expect(samples).not.toHaveAttribute("open");
    expect(screen.getByRole("radio", { name: /^Archivo/ })).toBeChecked();
    expect(screen.getByRole("button", { name: "Elegir archivo" })).toBeInTheDocument();
    expect(screen.queryByText("Panel de SQL Server")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("radio", { name: /^Base de datos/ }));
    expect(screen.getByText("Panel de SQL Server")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Elegir archivo" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("radio", { name: /^Proyecto/ }));
    expect(screen.getByText("Contenido de proyectos")).toBeInTheDocument();
    expect(screen.queryByText("Panel de SQL Server")).not.toBeInTheDocument();
  });

  it("abre en los proyectos guardados tras un cierre inesperado", () => {
    render(<LoadPhase {...loadPhaseProps({ children: <p>Contenido de proyectos</p>, previousExitUnclean: true })} />);
    expect(screen.getByRole("radio", { name: /^Proyecto/ })).toBeChecked();
    expect(screen.getByText("Contenido de proyectos")).toBeInTheDocument();
  });

  it("mantiene el panel de tareas en su propio disclosure, fuera del de proyectos", () => {
    render(
      <LoadPhase
        {...loadPhaseProps({
          children: <p>Contenido de proyectos</p>,
          reusableTaskPanel: (
            <details aria-label="Tareas reutilizables">
              <summary>Reutilizar una tarea</summary>
              <p>Configuración local guardada</p>
            </details>
          ),
        })}
      />,
    );

    const tasksPanel = screen.getByText("Reutilizar una tarea").closest("details");
    fireEvent.click(screen.getByRole("radio", { name: /^Proyecto/ }));
    const projectsPanel = screen.getByText("Contenido de proyectos").parentElement;
    expect(tasksPanel).not.toBeNull();
    expect(tasksPanel?.open).toBe(false);
    expect(projectsPanel).not.toContainElement(tasksPanel);
    expect(screen.getByText("Configuración local guardada")).toBeInTheDocument();
  });

  it("muestra una muestra acotada y bloquea la carga delimitada hasta revisar encabezados", () => {
    const onSheetAction = vi.fn();
    const previousDataset = {
      kind: "ready" as const,
      dataset: {
        fileName: "anterior.csv",
        fileSizeBytes: 10,
        rowCount: 1,
        columnCount: 1,
        columns: [{ name: "id", dataType: "String" }],
        rows: [["anterior"]],
      },
      pageOffset: 0,
      pageLoading: false,
    };
    const pendingInspection = delimitedHeaderInspection(delimitedSource);
    const { rerender } = render(
      <LoadPhase
        {...loadPhaseProps({ onSheetAction })}
        datasetStatus={previousDataset}
        inspection={pendingInspection}
      />,
    );

    expect(screen.getByRole("dialog", { name: "Revisar encabezados de ventas.csv" })).toBeInTheDocument();
    expect(screen.getByText("Leyendo los primeros 64 KiB del archivo para la vista previa…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Revisar esquema" })).toBeDisabled();
    expect(screen.getByRole("heading", { name: "anterior.csv" })).toBeInTheDocument();

    const readyInspection = completeDelimitedHeaderReview(pendingInspection, delimitedHeaderReview);
    rerender(
      <LoadPhase
        {...loadPhaseProps({ onSheetAction })}
        datasetStatus={previousDataset}
        inspection={readyInspection}
      />,
    );
    const interpretation = screen.getByRole("region", { name: "Vista previa de la interpretación" });
    expect(within(interpretation).getByLabelText("Muestra importada")).toBeInTheDocument();
    expect(screen.getByText("Separador detectado").parentElement).toHaveTextContent("“;”");

    fireEvent.click(screen.getByRole("radio", { name: /Conservar la primera fila como datos/ }));
    expect(onSheetAction).toHaveBeenCalledWith({ kind: "header_mode_changed", headerMode: "generated" });
    fireEvent.click(screen.getByRole("button", { name: "Revisar esquema" }));
    expect(onSheetAction).toHaveBeenCalledWith({ kind: "confirmed" });
    const reviewedInspection = completeSchemaPreview(readyInspection, {
      rowCount: 2,
      columns: delimitedHeaderReview.generated.columns,
      schemaMismatch: null,
    });
    rerender(
      <LoadPhase
        {...loadPhaseProps({ onSheetAction })}
        datasetStatus={previousDataset}
        inspection={reviewedInspection}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Cargar archivo" }));
    expect(onSheetAction).toHaveBeenCalledTimes(3);
    expect(onSheetAction).toHaveBeenLastCalledWith({ kind: "confirmed" });
    expect(screen.getByRole("heading", { name: "anterior.csv" })).toBeInTheDocument();
  });

  it("permite volver a leer el archivo con otro separador o codificación (PROD-02)", () => {
    const onReinterpret = vi.fn();
    const readyInspection = completeDelimitedHeaderReview(
      delimitedHeaderInspection(delimitedSource),
      delimitedHeaderReview,
    );
    render(<LoadPhase {...loadPhaseProps({})} inspection={readyInspection} onReinterpret={onReinterpret} />);

    fireEvent.click(screen.getByText("¿Columnas o acentos mal leídos?"));
    const reread = screen.getByRole("button", { name: "Volver a leer" });
    expect(reread).toBeDisabled();
    fireEvent.change(screen.getByRole("combobox", { name: "Separador" }), { target: { value: "|" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Codificación" }), { target: { value: "windows-1252" } });
    fireEvent.click(reread);
    expect(onReinterpret).toHaveBeenCalledWith("|", "windows-1252");

    fireEvent.change(screen.getByRole("combobox", { name: "Separador" }), { target: { value: "" } });
    fireEvent.click(reread);
    expect(onReinterpret).toHaveBeenLastCalledWith(null, "windows-1252");
  });

  it("marca las hojas ocultas y avisa de celdas combinadas y de una fila de título (PROD-19)", () => {
    const source: DatasetSourceInspection = {
      ...workbook,
      defaultSheetId: "sheet-1",
      sheets: [
        { id: "sheet-1", name: "Auxiliar", hidden: true, mergedCellCount: 0 },
        { id: "sheet-2", name: "Ventas", hidden: false, mergedCellCount: 3 },
      ],
    };
    const inspection = completeSchemaPreview(workbookInspection(source), {
      rowCount: 4,
      columns: [
        { name: "Informe de ventas 2026", dataType: "String" },
        { name: "column_2", dataType: "String" },
        { name: "column_3", dataType: "String" },
      ],
      schemaMismatch: null,
    });
    render(<LoadPhase {...loadPhaseProps()} inspection={inspection} />);

    // The hidden sheet stays listed, but the visible one is chosen.
    expect(screen.getByRole("option", { name: "Auxiliar (oculta)" })).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Hoja" })).toHaveValue("sheet-2");
    const notes = screen.getByRole("region", { name: "Avisos del libro" });
    expect(notes).toHaveTextContent("1 hoja oculta");
    expect(notes).toHaveTextContent("3 rangos de celdas combinadas");
    expect(notes).toHaveTextContent("La primera fila parece un título");
  });

  it("dice en qué fila encontró los encabezados cuando saltó filas de título (PROD-19)", () => {
    const inspection = completeSchemaPreview(workbookInspection(workbook), {
      rowCount: 2,
      columns: [{ name: "zona", dataType: "String" }, { name: "unidades", dataType: "Int64" }],
      schemaMismatch: null,
      titleRowCount: 3,
    });
    render(<LoadPhase {...loadPhaseProps()} inspection={inspection} />);
    const notes = screen.getByRole("region", { name: "Avisos del libro" });
    expect(notes).toHaveTextContent("Encabezados en la fila 4");
    expect(notes).toHaveTextContent("las 3 filas de encima");
    expect(notes).toHaveTextContent("«Generar encabezados»");
  });

  it("expone el diálogo accesible y emite acciones nominales para la hoja", () => {
    const onSheetAction = vi.fn();
    render(
      <LoadPhase
        {...loadPhaseProps({ onSheetAction })}
        inspection={workbookInspection(workbook)}
      />,
    );

    expect(screen.getByRole("heading", { name: "Elige un archivo o arrástralo a esta ventana" })).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Elegir hoja de libro.xlsx" })).toHaveAttribute(
      "aria-describedby",
      "sheet-description",
    );
    const summary = within(screen.getByRole("region", { name: "Resumen antes de cargar" }));
    expect(summary.getAllByText(/2[.,]0 KiB/)[0]).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Hoja" })).toHaveDisplayValue("Enero");
    expect(screen.getByRole("radio", { name: "Usar la primera fila como encabezados" })).toBeChecked();
    expect(screen.getByText(/puede ocupar bastante más memoria/)).toBeInTheDocument();
    const resourceSummary = screen.getByRole("region", { name: "Estimación de recursos" });
    expect(resourceSummary).toHaveTextContent("Aprox. 256 MiB (4 veces el archivo + 256 MiB)");
    expect(within(resourceSummary).getByText(/Copia de trabajo e historial inicial/)).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Hoja" })).toHaveFocus();
    fireEvent.change(screen.getByRole("combobox", { name: "Hoja" }), {
      target: { value: "sheet-2" },
    });
    fireEvent.click(screen.getByRole("radio", { name: "Generar encabezados (column_1, column_2…)" }));
    fireEvent.click(screen.getByRole("button", { name: "Revisar esquema" }));

    expect(onSheetAction).toHaveBeenNthCalledWith(1, { kind: "sheet_changed", sheetId: "sheet-2" });
    expect(onSheetAction).toHaveBeenNthCalledWith(2, {
      kind: "header_mode_changed",
      headerMode: "generated",
    });
    expect(onSheetAction).toHaveBeenNthCalledWith(3, { kind: "confirmed" });
  });

  it("conserva el dataset anterior visible mientras la carga se puede cancelar", () => {
    const onCancelLoad = vi.fn();
    render(
      <LoadPhase
        {...loadPhaseProps({ onCancelLoad })}
        datasetStatus={{
          kind: "loading",
          progress: { operation: "load", stage: "Leyendo filas", percent: 25 },
          cancelRequested: false,
          previous: {
            kind: "ready",
            dataset: {
              fileName: "anterior.csv",
              fileSizeBytes: 10,
              rowCount: 1,
              columnCount: 1,
              columns: [{ name: "id", dataType: "String" }],
              rows: [["1"]],
            },
            pageOffset: 0,
            pageLoading: false,
          },
        }}
        inspection={{ kind: "inspecting" }}
      />,
    );

    expect(screen.getByRole("heading", { name: "anterior.csv" })).toBeInTheDocument();
    expect(screen.getByLabelText("Progreso: Leyendo filas")).toHaveValue(25);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onCancelLoad).toHaveBeenCalledOnce();
  });

  it("cancelar una discrepancia conserva el dataset activo y descarta la selección pendiente", () => {
    const onSchemaMismatchAction = vi.fn();
    render(
      <LoadPhase
        {...loadPhaseProps({ onSchemaMismatchAction })}
        datasetStatus={{
          kind: "ready",
          dataset: {
            fileName: "anterior.csv",
            fileSizeBytes: 10,
            rowCount: 1,
            columnCount: 1,
            columns: [{ name: "id", dataType: "String" }],
            rows: [["1"]],
          },
          pageOffset: 0,
          pageLoading: false,
        }}
        inspection={{
          kind: "schema_mismatch",
          source: workbook,
          profile: {
            version: 1,
            format: "excel",
            sheetName: "Enero",
            headerMode: "firstRow",
            schema: [{ name: "id", dataType: "String" }],
          },
          mismatch: {
            code: "importProfileSchemaMismatch",
            missingColumns: ["id"],
            addedColumns: ["id_actual"],
            changedTypes: [],
          },
          sheetId: "sheet-1",
          headerMode: "firstRow",
        }}
      />,
    );

    expect(screen.getByRole("heading", { name: "anterior.csv" })).toBeInTheDocument();
    expect(screen.getByRole("alertdialog", { name: "El esquema difiere del perfil guardado" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancelar y conservar el archivo actual" }));
    expect(onSchemaMismatchAction).toHaveBeenCalledWith({ kind: "cancelled" });
    expect(screen.getByRole("heading", { name: "anterior.csv" })).toBeInTheDocument();
  });

  it("ofrece volver a elegir desde el historial y permite limpiarlo", () => {
    const onSelectRecent = vi.fn();
    const onClearRecent = vi.fn();
    const onRemoveRecent = vi.fn();
    render(
      <LoadPhase
        {...loadPhaseProps({
          recentDatasets: [recentDataset],
          onSelectRecent,
          onClearRecent,
          onRemoveRecent,
        })}
      />,
    );

    expect(screen.getByRole("heading", { name: "Archivos recientes" })).toBeInTheDocument();
    expect(screen.getByText("1 nombre recordado")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Buscar en el equipo: ventas.csv" }));
    fireEvent.click(screen.getByRole("button", { name: "Quitar ventas.csv del historial" }));
    fireEvent.click(screen.getByRole("button", { name: "Limpiar historial" }));

    expect(onSelectRecent).toHaveBeenCalledWith(recentDataset);
    expect(onRemoveRecent).toHaveBeenCalledWith("recent-ventas");
    expect(onClearRecent).toHaveBeenCalledOnce();
  });

  it("ofrece datasets de ejemplo locales mediante identificadores opacos", () => {
    const onSelectSample = vi.fn();
    const samples: SampleDatasetDescriptor[] = [
      {
        id: "quality",
        name: "Clientes · señales de calidad",
        format: "csv",
        description: "Nulos e identificadores.",
      },
    ];
    render(
      <LoadPhase
        {...loadPhaseProps({ sampleDatasets: samples, onSelectSample })}
      />,
    );
    expect(screen.getByText("Datos de ejemplo").closest("details")).not.toHaveAttribute("open");
    fireEvent.click(screen.getByRole("button", { name: /Clientes · señales de calidad/ }));
    expect(onSelectSample).toHaveBeenCalledWith("quality");
  });

  it("deshabilita volver a elegir fuera de Tauri, pero conserva el historial visible", () => {
    render(
      <LoadPhase
        {...loadPhaseProps({
          runtime: { kind: "browser" },
          recentDatasets: [recentDataset],
        })}
      />,
    );

    expect(screen.getByRole("button", { name: "Buscar en el equipo: ventas.csv" })).toBeDisabled();
    expect(screen.getByText("ventas.csv")).toBeInTheDocument();
  });

  it("actualiza el resumen cuando cambian la hoja y el modo de encabezados", () => {
    const initialInspection = workbookInspection(workbook);
    if (initialInspection.kind !== "sheet") throw new Error("Se esperaba seleccionar una hoja.");

    const { rerender } = render(
      <LoadPhase {...loadPhaseProps()} inspection={initialInspection} />,
    );

    rerender(
      <LoadPhase
        {...loadPhaseProps()}
        inspection={{
          ...initialInspection,
          selectedSheetId: "sheet-2",
          headerMode: "generated",
        }}
      />,
    );

    expect(screen.getByRole("combobox", { name: "Hoja" })).toHaveDisplayValue("Febrero");
    expect(screen.getByRole("radio", { name: "Generar encabezados (column_1, column_2…)" })).toBeChecked();
  });

  it("pide confirmación nominal antes de cargar una fuente costosa", () => {
    const onResourcePreflightAction = vi.fn();
    const source: DatasetSourceInspection = {
      ...workbook,
      format: "csv",
      fileName: "clientes-grande.csv",
      fileSizeBytes: 512 * 1024 * 1024,
      sheets: [],
      defaultSheetId: null,
      resourceEstimate: {
        processingPath: "sourceBacked",
        estimatedMaterializationRamBytes: 2.25 * 1024 * 1024 * 1024,
        estimatedTemporaryDiskBytes: null,
      },
    };
    render(
      <LoadPhase
        {...loadPhaseProps({ onResourcePreflightAction })}
        inspection={{ kind: "resource_preflight", source }}
      />,
    );

    const dialog = screen.getByRole("dialog", { name: "Memoria y disco que usará la carga" });
    expect(within(dialog).getByText(/Por bloques, desde el disco/)).toBeInTheDocument();
    expect(dialog).toHaveTextContent(localeText("Aprox. 2.3 GiB"));
    expect(within(dialog).getByText(/No crea otra copia/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Continuar con la carga" }));
    expect(onResourcePreflightAction).toHaveBeenCalledWith({ kind: "confirmed" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(onResourcePreflightAction).toHaveBeenLastCalledWith({ kind: "cancelled" });
  });
});

describe("LoadPhase: ramas de error, cancelación, codificación y perfil (QA-12)", () => {
  const profile = {
    version: 1 as const,
    format: "csv" as const,
    headerMode: "firstRow" as const,
    schema: [{ name: "id", dataType: "String" }],
  };

  it("explica el cierre inesperado según el último proyecto guardado", () => {
    const onDismissPreviousExit = vi.fn();
    const view = render(<LoadPhase {...loadPhaseProps({ previousExitUnclean: true, onDismissPreviousExit })} lastSavedProject={undefined} />);
    expect(screen.getByRole("heading", { name: "La sesión anterior se cerró de forma inesperada" })).toBeInTheDocument();
    expect(screen.getByText(/Lo que no estaba guardado se perdió/)).toBeInTheDocument();
    view.rerender(<LoadPhase {...loadPhaseProps({ previousExitUnclean: true, onDismissPreviousExit })} lastSavedProject={null} />);
    expect(screen.getByText(/No había proyectos guardados/)).toBeInTheDocument();
    view.rerender(<LoadPhase
      {...loadPhaseProps({ previousExitUnclean: true, onDismissPreviousExit })}
      lastSavedProject={{ name: "Ventas", updatedAt: "2026-10-02T10:00:00Z" }}
    />);
    expect(screen.getByText(/Último guardado: .*\(Ventas\)/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Entendido" }));
    expect(onDismissPreviousExit).toHaveBeenCalledOnce();
  });

  it("avisa de los informes de fallo de la sesión anterior y dice dónde están (PROD-14)", () => {
    const onDismissCrashReports = vi.fn();
    const view = render(<LoadPhase {...loadPhaseProps({ recentCrashReports: 3, onDismissCrashReports })} />);
    const notice = screen.getByRole("region", { name: "Columnia tuvo un fallo interno" });
    expect(notice).toHaveTextContent("3 informes de fallo");
    expect(notice).toHaveTextContent("crash-reports");
    expect(notice).toHaveTextContent("no incluyen tus datos");
    fireEvent.click(within(notice).getByRole("button", { name: "Entendido" }));
    expect(onDismissCrashReports).toHaveBeenCalledOnce();
    view.rerender(<LoadPhase {...loadPhaseProps({ recentCrashReports: 1 })} />);
    expect(screen.getByRole("region", { name: "Columnia tuvo un fallo interno" })).toHaveTextContent("1 informe de fallo");
    view.rerender(<LoadPhase {...loadPhaseProps({ recentCrashReports: 0 })} />);
    expect(screen.queryByRole("region", { name: "Columnia tuvo un fallo interno" })).not.toBeInTheDocument();
  });

  it("avisa de un catálogo apartado y dice dónde quedó (ARQ-02)", () => {
    const onDismissSetAsideCatalogs = vi.fn();
    render(<LoadPhase
      {...loadPhaseProps({ onDismissSetAsideCatalogs })}
      setAsideCatalogs={["C:/datos/delivery-presets.sqlite3.unreadable-1"]}
    />);
    expect(screen.getByRole("heading", { name: "Se apartó un catálogo que no se podía abrir" })).toBeInTheDocument();
    expect(screen.getByText("C:/datos/delivery-presets.sqlite3.unreadable-1")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Entendido" }));
    expect(onDismissSetAsideCatalogs).toHaveBeenCalledOnce();
  });

  it("deja cancelar la inspección de un libro y reintentar una cancelación fallida", () => {
    const onCancelWorkbookInspection = vi.fn();
    const onRetrySelectionCancellation = vi.fn();
    const view = render(<LoadPhase
      {...loadPhaseProps({ onCancelWorkbookInspection, onRetrySelectionCancellation })}
      inspection={{ kind: "workbook_inspecting", source: workbook }}
    />);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar inspección" }));
    expect(onCancelWorkbookInspection).toHaveBeenCalledOnce();
    view.rerender(<LoadPhase
      {...loadPhaseProps({ onCancelWorkbookInspection, onRetrySelectionCancellation })}
      inspection={{ kind: "workbook_inspecting", source: workbook }}
      workbookInspectionCancellationPending
    />);
    expect(screen.getByRole("button", { name: "Cancelando inspección…" })).toBeDisabled();

    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ kind: "selection_cancelling", source: workbook }} />);
    expect(screen.getByText(/Cancelando la selección de/)).toBeInTheDocument();

    view.rerender(<LoadPhase
      {...loadPhaseProps({ onRetrySelectionCancellation })}
      inspection={{ kind: "selection_cancellation_failed", source: workbook, message: "La lectura sigue activa.", cancelPending: false, discardPending: false }}
    />);
    expect(screen.getByRole("alert")).toHaveTextContent("La lectura sigue activa.");
    fireEvent.click(screen.getByRole("button", { name: "Reintentar cancelación" }));
    expect(onRetrySelectionCancellation).toHaveBeenCalledOnce();
  });

  it("muestra los errores de carga y de importación", () => {
    const view = render(<LoadPhase {...loadPhaseProps()} datasetStatus={{ kind: "error", message: "archivo dañado" }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("No se pudo cargar el archivo: archivo dañado");
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ kind: "error", message: "formato desconocido" }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("No se pudo importar el archivo: formato desconocido");
  });

  it("pinta el error junto al botón de elegir archivo, dice qué hacer y lo retira al cambiar de fuente", () => {
    render(
      <LoadPhase
        {...loadPhaseProps({ databaseImportPanel: <p>Panel de SQL Server</p> })}
        inspection={{ kind: "error", message: "formato desconocido" }}
      />,
    );
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("vuelve a elegirlo");
    expect(alert.closest(".load-brief")).toBe(screen.getByRole("button", { name: "Elegir archivo" }).closest(".load-brief"));

    fireEvent.click(screen.getByRole("radio", { name: /^Base de datos/ }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: /^Archivo/ }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    // A new attempt that fails the same way is shown again.
    fireEvent.click(screen.getByRole("button", { name: "Elegir archivo" }));
    expect(screen.getByRole("alert")).toHaveTextContent("formato desconocido");
  });

  it("revisa una tabla de base de datos por su nombre y no como un archivo Parquet", () => {
    const source: DatasetSourceInspection = {
      ...delimitedSource,
      selectionId: "db-selection",
      fileName: "dbo.Ventas.parquet",
      format: "parquet",
    };
    const inspection = completeSchemaPreview(workbookInspection(source, null), {
      rowCount: 3,
      columns: [{ name: "ID", dataType: "String" }],
      schemaMismatch: null,
    } as Parameters<typeof completeSchemaPreview>[1]);
    render(
      <LoadPhase
        {...loadPhaseProps()}
        inspection={inspection}
        databaseRead={{
          selectionId: "db-selection", table: "dbo.Ventas", engine: "SQL Server", server: "localhost",
          rowsImported: 3, rowLimit: 100_000, moreRowsAvailable: false,
        }}
      />,
    );
    const dialog = screen.getByRole("dialog", { name: "Revisar la tabla dbo.Ventas" });
    expect(dialog).toHaveTextContent("SQL Server · localhost");
    expect(dialog).toHaveTextContent("3 (la tabla completa)");
    expect(dialog).not.toHaveTextContent(/parquet/i);
    expect(within(dialog).getByRole("button", { name: "Cargar tabla" })).toBeInTheDocument();
  });

  it("ofrece reutilizar, ignorar o cancelar el perfil guardado", () => {
    const onProfileReviewAction = vi.fn();
    render(<LoadPhase
      {...loadPhaseProps({ onProfileReviewAction })}
      pendingTaskName="Ventas mensuales"
      inspection={{ kind: "profile_review", source: delimitedSource, profile }}
    />);
    const dialog = screen.getByRole("dialog", { name: "¿Usar el perfil de importación guardado?" });
    expect(dialog).toHaveTextContent("de 1 columna.");
    expect(dialog).toHaveTextContent("Ventas mensuales");
    fireEvent.click(within(dialog).getByRole("button", { name: "Usar perfil y revisar esquema" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Importar sin perfil" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(onProfileReviewAction.mock.calls.map(([action]) => action.kind)).toEqual([
      "use_profile", "use_defaults", "cancelled", "cancelled",
    ]);
  });

  it("cierra el preflight de recursos con Esc", () => {
    const onResourcePreflightAction = vi.fn();
    render(<LoadPhase {...loadPhaseProps({ onResourcePreflightAction })} inspection={{ kind: "resource_preflight", source: delimitedSource }} />);
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(onResourcePreflightAction).toHaveBeenCalledWith({ kind: "cancelled" });
  });

  it("resume más de doce diferencias de esquema y deja importar o conservar", () => {
    const onSchemaMismatchAction = vi.fn();
    const mismatch = {
      code: "importProfileSchemaMismatch" as const,
      missingColumns: Array.from({ length: 6 }, (_, index) => `vieja_${index}`),
      addedColumns: Array.from({ length: 6 }, (_, index) => `nueva_${index}`),
      changedTypes: [
        { column: "total", expected: "Int64", actual: "String" },
        { column: "fecha", expected: "Date", actual: "String" },
      ],
    };
    render(<LoadPhase
      {...loadPhaseProps({ onSchemaMismatchAction })}
      pendingTaskName="Ventas"
      inspection={{ kind: "schema_mismatch", source: delimitedSource, profile, mismatch, sheetId: null, headerMode: "firstRow" }}
    />);
    const list = screen.getByRole("list", { name: "Diferencias de esquema" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(13);
    expect(list).toHaveTextContent("Y 2 diferencias más.");
    expect(screen.getByRole("alertdialog")).toHaveTextContent("La tarea “Ventas” no se aplicará");
    fireEvent.click(screen.getByRole("button", { name: "Importar con esquema nuevo" }));
    fireEvent.keyDown(screen.getByRole("alertdialog"), { key: "Escape" });
    expect(onSchemaMismatchAction.mock.calls.map(([action]) => action.kind)).toEqual(["import_new_schema", "cancelled"]);
  });

  it("propone convertir un CSV en Windows-1252 y reintentar la muestra tras otro error", () => {
    const onConvertEncoding = vi.fn();
    const onRetryHeaderPreview = vi.fn();
    const onSheetAction = vi.fn();
    const pending = delimitedHeaderInspection(delimitedSource);
    if (pending.kind !== "sheet") throw new Error("estado inesperado");
    const view = render(<LoadPhase
      {...loadPhaseProps({ onConvertEncoding, onRetryHeaderPreview, onSheetAction })}
      inspection={{ ...pending, headerReviewLoading: false, error: `${LEGACY_ENCODING_PREFIX}Año` }}
    />);
    expect(screen.getByRole("heading", { name: "Leer como Excel para Windows" })).toBeInTheDocument();
    expect(screen.getByText(/Así se leerá: «Año»/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Convertir y continuar" }));
    expect(onConvertEncoding).toHaveBeenCalledOnce();

    view.rerender(<LoadPhase
      {...loadPhaseProps({ onConvertEncoding, onRetryHeaderPreview, onSheetAction })}
      inspection={{ ...pending, headerReviewLoading: false, error: "muestra ilegible" }}
    />);
    expect(screen.getByRole("alert")).toHaveTextContent("No se pudo previsualizar el archivo: muestra ilegible");
    fireEvent.click(screen.getByRole("button", { name: "Reintentar muestra" }));
    expect(onRetryHeaderPreview).toHaveBeenCalledOnce();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(onSheetAction).toHaveBeenCalledWith({ kind: "cancelled" });
  });

  it("muestra cabeceras repetidas sin claves duplicadas de React (COD-10)", () => {
    const keyWarnings = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const repeated = {
      ...delimitedHeaderReview,
      firstRow: {
        ...delimitedHeaderReview.firstRow,
        columns: [{ name: "id", dataType: "String" }, { name: "id", dataType: "String" }],
        rows: [["1", "2"]],
      },
    };
    const ready = completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), repeated);
    render(<LoadPhase {...loadPhaseProps()} inspection={ready} />);
    const sample = screen.getByLabelText("Muestra importada");
    expect(within(sample).getAllByRole("columnheader", { name: "id" })).toHaveLength(2);
    expect(keyWarnings.mock.calls.flat().join(" ")).not.toMatch(/same key/);
    keyWarnings.mockRestore();
  });

  it("emite las convenciones y el perfil guardado, y las desactiva en lectura por bloques", () => {
    const onSheetAction = vi.fn();
    const ready = completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource, profile), delimitedHeaderReview);
    if (ready.kind !== "sheet") throw new Error("estado inesperado");
    const view = render(<LoadPhase {...loadPhaseProps({ onSheetAction })} inspection={{ ...ready, headerMode: "generated" }} />);
    fireEvent.click(screen.getByRole("radio", { name: /Usar la primera fila como encabezados/ }));
    expect(onSheetAction).toHaveBeenCalledWith({ kind: "header_mode_changed", headerMode: "firstRow" });
    fireEvent.change(screen.getByLabelText("Fechas"), { target: { value: "dmy" } });
    expect(onSheetAction).toHaveBeenCalledWith({ kind: "date_convention_changed", value: "dmy" });
    const profileToggle = screen.queryByRole("checkbox", { name: /Usar/ });
    if (profileToggle) {
      fireEvent.click(profileToggle);
      expect(onSheetAction).toHaveBeenCalledWith(expect.objectContaining({ kind: "profile_toggled" }));
    }

    const sourceBacked = {
      ...delimitedSource,
      resourceEstimate: { ...delimitedSource.resourceEstimate, processingPath: "sourceBacked" as const },
    };
    view.rerender(<LoadPhase {...loadPhaseProps({ onSheetAction })} inspection={{ ...ready, source: sourceBacked }} />);
    expect(screen.getByText(/Este archivo se lee por bloques; las conversiones de fecha y número solo se aplican a archivos de menos de 512/)).toBeInTheDocument();
  });

  it("solo avisa de la verificación del formato local cuando el origen es un archivo (AUD-062)", () => {
    const view = render(<LoadPhase {...loadPhaseProps()} inspection={{ kind: "inspecting" }} />);
    expect(screen.getByText("Esperando el archivo y comprobando su formato…")).toBeInTheDocument();
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ kind: "inspecting", origin: "database" }} />);
    expect(screen.queryByText(/comprobando su formato/)).not.toBeInTheDocument();
  });

  it("no falla cuando una acción opcional no recibe manejador", () => {
    const pending = delimitedHeaderInspection(delimitedSource);
    if (pending.kind !== "sheet") throw new Error("estado inesperado");
    const minimal = {
      runtime: { kind: "connected" as const },
      datasetStatus: { kind: "empty" as const },
      recentDatasets: [],
      onSelect: () => undefined,
      onSelectRecent: () => undefined,
      onClearRecent: () => undefined,
      onRemoveRecent: () => undefined,
      onSheetAction: () => undefined,
      onCancelLoad: () => undefined,
    };
    const view = render(<LoadPhase {...minimal} previousExitUnclean inspection={{ kind: "workbook_inspecting", source: workbook }} />);
    fireEvent.click(screen.getByRole("button", { name: "Entendido" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "idle" }} recentCrashReports={2} setAsideCatalogs={["C:/datos/presets.unreadable-1"]} />);
    for (const dismiss of screen.getAllByRole("button", { name: "Entendido" })) fireEvent.click(dismiss);
    // The parent owns the notices: without a handler they stay on screen.
    expect(screen.getByRole("region", { name: "Columnia tuvo un fallo interno" })).toBeInTheDocument();
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "workbook_inspecting", source: workbook }} />);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar inspección" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "selection_cancellation_failed", source: workbook, message: "x", cancelPending: false, discardPending: false }} />);
    fireEvent.click(screen.getByRole("button", { name: "Reintentar cancelación" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "profile_review", source: delimitedSource, profile }} />);
    fireEvent.click(screen.getByRole("button", { name: "Importar sin perfil" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "resource_preflight", source: delimitedSource }} />);
    fireEvent.click(screen.getByRole("button", { name: "Continuar con la carga" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "schema_mismatch", source: delimitedSource, profile, mismatch: { code: "importProfileSchemaMismatch", missingColumns: ["a"], addedColumns: [], changedTypes: [] }, sheetId: null, headerMode: null }} />);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar y conservar el archivo actual" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ ...pending, headerReviewLoading: false, error: `${LEGACY_ENCODING_PREFIX}x` }} />);
    fireEvent.click(screen.getByRole("button", { name: "Convertir y continuar" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ ...pending, headerReviewLoading: false, error: "y" }} />);
    fireEvent.click(screen.getByRole("button", { name: "Reintentar muestra" }));
    view.rerender(<LoadPhase {...minimal} inspection={completeDelimitedHeaderReview(pending, delimitedHeaderReview)} />);
    fireEvent.click(screen.getByText("¿Columnas o acentos mal leídos?"));
    fireEvent.change(screen.getByRole("combobox", { name: "Separador" }), { target: { value: "|" } });
    fireEvent.click(screen.getByRole("button", { name: "Volver a leer" }));
    view.rerender(<LoadPhase {...minimal} inspection={{ kind: "idle" }} sampleDatasets={[{ id: "s", name: "Clientes de prueba", format: "csv", description: "d" }]} />);
    fireEvent.click(screen.getByRole("button", { name: /Clientes de prueba/ }));
    expect(screen.getByRole("button", { name: /Clientes de prueba/ })).toBeEnabled();
  });
  it("usa el singular y el plural en los avisos de un libro con hojas ocultas", () => {
    const source: DatasetSourceInspection = {
      ...workbook,
      sheets: [
        { id: "sheet-1", name: "Auxiliar", hidden: true, mergedCellCount: 0 },
        { id: "sheet-2", name: "Cálculos", hidden: true, mergedCellCount: 0 },
        { id: "sheet-3", name: "Ventas", hidden: false, mergedCellCount: 1 },
      ],
    };
    const inspection = completeSchemaPreview(workbookInspection(source), {
      rowCount: 10,
      columns: [{ name: "zona", dataType: "String" }, { name: "unidades", dataType: "Int64" }],
      schemaMismatch: null,
      titleRowCount: 1,
    });
    render(<LoadPhase {...loadPhaseProps()} inspection={inspection} />);
    const notes = screen.getByRole("region", { name: "Avisos del libro" });
    expect(notes).toHaveTextContent("El libro tiene 2 hojas ocultas en Excel; aparecen en la lista");
    expect(notes).toHaveTextContent("Esta hoja tiene 1 rango de celdas combinadas");
    expect(notes).toHaveTextContent("Encabezados en la fila 2: la fila de encima parecía un título y no se carga");
  });

  it("avisa de las columnas que se quedan como texto y de un archivo sin columnas", () => {
    const withUnconverted = completeSchemaPreview(workbookInspection(workbook), {
      rowCount: 3,
      columns: [{ name: "importe", dataType: "String" }, { name: "fecha", dataType: "String" }],
      schemaMismatch: null,
      unconvertedColumns: [
        { column: "importe", convention: "number", invalidCount: 1, example: "N/A" },
        { column: "fecha", convention: "date", invalidCount: 12, example: "31/02/2026" },
      ],
    });
    const view = render(<LoadPhase {...loadPhaseProps()} inspection={withUnconverted} />);
    const note = screen.getByText("Algunas columnas se quedan como texto.").closest("div");
    expect(note).toHaveTextContent("importe: 1 valor no es un número (por ejemplo, «N/A»)");
    expect(note).toHaveTextContent("fecha: 12 valores no son una fecha (por ejemplo, «31/02/2026»)");

    const empty = completeSchemaPreview(workbookInspection(workbook), {
      rowCount: 0,
      columns: [],
      schemaMismatch: null,
    });
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={empty} />);
    expect(screen.getByText("No se detectaron columnas.")).toBeInTheDocument();
    expect(screen.queryByText("Ver columnas y tipos")).not.toBeInTheDocument();
  });

  it("muestra el separador de tabulación y avisa cuando la muestra del archivo quedó truncada", () => {
    const tabbed = {
      delimiter: "	",
      firstRow: { ...delimitedHeaderReview.firstRow, sampleTruncated: true },
      generated: delimitedHeaderReview.generated,
    };
    const view = render(<LoadPhase
      {...loadPhaseProps()}
      inspection={completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), tabbed)}
    />);
    expect(screen.getByText("Separador detectado").parentElement).toHaveTextContent("Tabulador");
    expect(screen.getByText("La muestra quedó truncada y puede no representar el archivo entero.")).toBeInTheDocument();

    const noColumns = {
      delimiter: ";",
      firstRow: { ...delimitedHeaderReview.firstRow, columns: [], rows: [] },
      generated: delimitedHeaderReview.generated,
    };
    view.rerender(<LoadPhase
      {...loadPhaseProps()}
      inspection={completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), noColumns)}
    />);
    expect(screen.getByText("No se detectaron columnas en la muestra.")).toBeInTheDocument();
    expect(screen.queryByLabelText("Muestra importada")).not.toBeInTheDocument();
  });

  it("habla en plural cuando se apartan varios catálogos y vuelve a Archivo si la fuente elegida desaparece", () => {
    const view = render(<LoadPhase
      {...loadPhaseProps({ children: <p>Contenido de proyectos</p> })}
      setAsideCatalogs={["C:/datos/tareas.unreadable-1", "C:/datos/presets.unreadable-1"]}
    />);
    expect(screen.getByText(/catálogos nuevos y vacíos de tareas/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: /^Proyecto/ }));
    expect(screen.getByText("Contenido de proyectos")).toBeInTheDocument();

    view.rerender(<LoadPhase {...loadPhaseProps()} />);
    expect(screen.queryByRole("radio", { name: /^Proyecto/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Elegir archivo" })).toBeInTheDocument();
  });

  it("asocia el motivo de ocupado a la selección y deja el botón principal enfocable (AUD-059)", () => {
    const onSelect = vi.fn();
    const onSelectSample = vi.fn();
    const sampleDatasets = [{ id: "quality", name: "Clientes", format: "csv", description: "Nulos." }];
    const { rerender } = render(<LoadPhase {...loadPhaseProps({ disabled: true, onSelect, onSelectSample, sampleDatasets })} />);
    const select = screen.getByRole("button", { name: "Elegir archivo" });
    expect(select).toHaveAttribute("aria-disabled", "true");
    expect(select).toHaveAttribute("aria-describedby", "busy-reason");
    expect(select).not.toBeDisabled();
    fireEvent.click(select);
    expect(onSelect).not.toHaveBeenCalled();
    const sample = screen.getByRole("button", { name: /Clientes/ });
    expect(sample).toBeDisabled();
    expect(sample).toHaveAttribute("aria-describedby", "busy-reason");

    rerender(<LoadPhase {...loadPhaseProps({ disabled: false, onSelect, onSelectSample, sampleDatasets })} />);
    expect(screen.getByRole("button", { name: /Clientes/ })).not.toHaveAttribute("aria-describedby");
    const ready = screen.getByRole("button", { name: "Elegir archivo" });
    expect(ready).not.toHaveAttribute("aria-disabled");
    expect(ready).not.toHaveAttribute("aria-describedby");
    fireEvent.click(ready);
    expect(onSelect).toHaveBeenCalledOnce();
  });
});

describe("LoadPhase: dataset cargado, errores, atajo y diálogo (crítica del 2026-11-13)", () => {
  const loaded = {
    kind: "ready" as const,
    dataset: {
      fileName: "ventas.csv",
      fileSizeBytes: 2048,
      rowCount: 1200,
      columnCount: 4,
      columns: [{ name: "id", dataType: "String" }],
      rows: [["1"]],
    },
    pageOffset: 0,
    pageLoading: false,
  };

  it("con un dataset pone nombre, cifras y «Continuar a Limpiar» arriba, y debajo «Cambiar de datos»", () => {
    const onContinue = vi.fn();
    render(
      <LoadPhase
        {...loadPhaseProps({ onContinue, databaseImportPanel: <p>Panel de SQL Server</p> })}
        datasetStatus={loaded}
      />,
    );

    const header = screen.getByRole("heading", { name: "ventas.csv" }).closest("header");
    const metrics = screen.getByLabelText("Resumen del archivo");
    // The figures follow the heading, not the end of the page.
    expect(header?.nextElementSibling).toBe(metrics);
    const primaries = document.querySelectorAll(".primary-action");
    expect(primaries).toHaveLength(1);
    const toReview = within(header as HTMLElement).getByRole("button", { name: "Continuar a Limpiar" });
    expect(primaries[0]).toBe(toReview);
    fireEvent.click(toReview);
    expect(onContinue).toHaveBeenCalledOnce();

    // The source cards sit in a collapsed «Cambiar de datos»; the file button stays visible.
    const change = screen.getByText("Cambiar de datos");
    const changeDetails = change.closest("details") as HTMLDetailsElement;
    expect(changeDetails).not.toHaveAttribute("open");
    expect(change.closest("summary")).not.toBeNull();
    const other = screen.getByRole("button", { name: "Elegir otro archivo" });
    expect(other).toHaveClass("secondary-action");
    expect(change.compareDocumentPosition(other) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const hint = screen.getByText(/También puedes arrastrar un archivo compatible/);
    expect(hint).not.toHaveAttribute("role");

    changeDetails.open = true;
    fireEvent.click(screen.getByRole("radio", { name: /^Base de datos/ }));
    expect(screen.queryByRole("button", { name: "Elegir otro archivo" })).not.toBeInTheDocument();
    expect(screen.queryByText(/También puedes arrastrar/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Continuar a Limpiar" })).toBeInTheDocument();
  });

  it("deshabilita «Continuar a Limpiar» con el motivo mientras hay trabajo en curso", () => {
    render(<LoadPhase {...loadPhaseProps({ onContinue: () => undefined, continueDisabled: true })} datasetStatus={loaded} />);
    const toReview = screen.getByRole("button", { name: "Continuar a Limpiar" });
    expect(toReview).toBeDisabled();
    expect(toReview).toHaveAttribute("aria-describedby", "busy-reason");
  });

  it("sin dataset no ofrece continuar", () => {
    render(<LoadPhase {...loadPhaseProps({ onContinue: () => undefined })} />);
    expect(screen.queryByRole("button", { name: "Continuar a Limpiar" })).not.toBeInTheDocument();
    expect(screen.queryByText("Cambiar de datos")).not.toBeInTheDocument();
  });

  it("con un dataset cargado, Ctrl+O abre el selector aunque «Cambiar de datos» esté cerrado", () => {
    const onSelect = vi.fn();
    render(<LoadPhase {...loadPhaseProps({ onSelect })} datasetStatus={loaded} />);
    expect(screen.getByText("Cambiar de datos").closest("details")).not.toHaveAttribute("open");
    fireEvent.keyDown(document.body, { key: "o", ctrlKey: true });
    expect(onSelect).toHaveBeenCalledOnce();
  });

  it("con un dataset, el error de elegir archivo sale junto a «Elegir otro archivo»", () => {
    render(<LoadPhase {...loadPhaseProps()} datasetStatus={loaded} inspection={{ kind: "error", message: "formato desconocido" }} />);
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("Tu archivo actual no cambió.");
    expect(alert.closest(".load-change")).toBe(screen.getByRole("button", { name: "Elegir otro archivo" }).closest(".load-change"));
  });

  it("lleva el foco al error si estaba en el botón o en ninguna parte, y no lo roba de otro control", () => {
    const view = render(<><button type="button">Otro control</button><LoadPhase {...loadPhaseProps()} /></>);
    const choose = screen.getByRole("button", { name: "Elegir archivo" });
    choose.focus();
    view.rerender(<><button type="button">Otro control</button><LoadPhase {...loadPhaseProps()} inspection={{ kind: "error", message: "formato desconocido" }} /></>);
    const errors = screen.getByRole("alert").closest(".load-errors");
    expect(errors).toHaveAttribute("tabindex", "-1");
    expect(errors).toHaveFocus();

    // From <body> as well (the native picker or a closed dialog leaves it there).
    view.rerender(<><button type="button">Otro control</button><LoadPhase {...loadPhaseProps()} /></>);
    (document.activeElement as HTMLElement | null)?.blur();
    view.rerender(<><button type="button">Otro control</button><LoadPhase {...loadPhaseProps()} datasetStatus={{ kind: "error", message: "archivo dañado" }} /></>);
    expect(screen.getByRole("alert").closest(".load-errors")).toHaveFocus();

    // Someone already working elsewhere keeps the focus.
    view.rerender(<><button type="button">Otro control</button><LoadPhase {...loadPhaseProps()} /></>);
    const other = screen.getByRole("button", { name: "Otro control" });
    other.focus();
    view.rerender(<><button type="button">Otro control</button><LoadPhase {...loadPhaseProps()} inspection={{ kind: "error", message: "otra vez" }} /></>);
    expect(screen.getByRole("alert")).toBeInTheDocument();
    expect(other).toHaveFocus();
  });

  it("abre «Elegir archivo» con Ctrl+O, salvo en un campo de texto o con otra fuente", () => {
    const onSelect = vi.fn();
    render(
      <LoadPhase
        {...loadPhaseProps({ onSelect, databaseImportPanel: <input aria-label="Servidor" /> })}
      />,
    );
    expect(screen.getByRole("button", { name: "Elegir archivo" })).toHaveAttribute("aria-keyshortcuts", "Control+O");
    expect(screen.getByText(/Atajo: Ctrl\+O/)).toBeInTheDocument();

    const shortcut = fireEvent.keyDown(document.body, { key: "o", ctrlKey: true });
    expect(onSelect).toHaveBeenCalledOnce();
    expect(shortcut).toBe(false);
    fireEvent.keyDown(document.body, { key: "o", ctrlKey: true, shiftKey: true });
    fireEvent.keyDown(document.body, { key: "o", ctrlKey: true, altKey: true });
    fireEvent.keyDown(document.body, { key: "o" });
    expect(onSelect).toHaveBeenCalledOnce();

    const database = screen.getByRole("radio", { name: /^Base de datos/ });
    fireEvent.mouseEnter(database.closest("label")!);
    fireEvent.focus(database);
    fireEvent.click(database);
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Servidor" }), { key: "o", ctrlKey: true });
    fireEvent.keyDown(document.body, { key: "o", ctrlKey: true });
    expect(onSelect).toHaveBeenCalledOnce();
  });

  it("no responde a Ctrl+O mientras la selección no está disponible", () => {
    const onSelect = vi.fn();
    render(<LoadPhase {...loadPhaseProps({ onSelect, disabled: true })} />);
    fireEvent.keyDown(document.body, { key: "O", ctrlKey: true });
    expect(onSelect).not.toHaveBeenCalled();
  });

  it("presenta los ejemplos como filas con su acción, como los recientes", () => {
    const onSelectSample = vi.fn();
    render(<LoadPhase {...loadPhaseProps({
      onSelectSample,
      sampleDatasets: [{ id: "quality", name: "Clientes", format: "csv", description: "Nulos." }],
    })} />);
    const row = screen.getByText("Clientes").closest("li");
    expect(row).toHaveClass("recent-datasets__item");
    expect(row).toHaveTextContent("Nulos. · CSV");
    fireEvent.click(within(row as HTMLElement).getByRole("button", { name: "Cargar el ejemplo Clientes" }));
    expect(onSelectSample).toHaveBeenCalledWith("quality");
    expect(document.querySelector(".sample-datasets__item")).toBeNull();
  });

  it("el diálogo de importación tiene una sola región viva y las acciones al pie", () => {
    const reviewed = completeSchemaPreview(
      completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), delimitedHeaderReview),
      { rowCount: 2, columns: delimitedHeaderReview.firstRow.columns, schemaMismatch: null },
    );
    render(<LoadPhase {...loadPhaseProps()} inspection={reviewed} />);
    const dialog = screen.getByRole("dialog", { name: "Revisar encabezados de ventas.csv" });
    // No live region inside another one.
    expect(dialog.querySelectorAll("[aria-live] [aria-live], [aria-live] [role='status'], [aria-live] [role='alert']")).toHaveLength(0);
    expect(within(dialog).getByRole("status")).toHaveTextContent("2 filas · 1 columnas");
    const actions = within(dialog).getByRole("button", { name: "Cargar archivo" }).parentElement;
    expect(actions).toHaveClass("sheet-dialog__actions--sticky");
  });

  it("avisa de columnas de texto con nombre de fecha cuando las fechas están sin definir", () => {
    const columns = [
      { name: "id", dataType: "Int64" },
      { name: "fecha_alta", dataType: "String" },
      { name: "created_at", dataType: "String" },
    ];
    const reviewed = completeSchemaPreview(
      completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), delimitedHeaderReview),
      { rowCount: 2, columns, schemaMismatch: null },
    );
    if (reviewed.kind !== "sheet") throw new Error("estado inesperado");
    const view = render(<LoadPhase {...loadPhaseProps()} inspection={reviewed} />);
    const hint = screen.getByText(/Estas columnas parecen de fechas/).closest("p");
    expect(hint).toHaveTextContent("«fecha_alta», «created_at». Con las fechas en «Sin definir» se cargarán como texto.");
    expect(hint).toHaveTextContent("«Interpretación de fechas y números (opcional)»");
    expect(hint).not.toHaveClass("notice");
    // The options follow the hint and come before the column table.
    const options = screen.getByText("Interpretación de fechas y números (opcional)").closest("fieldset") as HTMLFieldSetElement;
    const columnsToggle = screen.getByLabelText("Columnas y tipos detectados");
    expect(hint!.compareDocumentPosition(options) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(options.compareDocumentPosition(columnsToggle) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(hint).toHaveTextContent("aquí debajo");

    // Read by blocks, the conventions are not available: the hint points to Limpiar.
    const sourceBacked = {
      ...reviewed,
      source: { ...reviewed.source, resourceEstimate: { ...reviewed.source.resourceEstimate, processingPath: "sourceBacked" as const } },
    };
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={sourceBacked} />);
    expect(screen.getByText(/Estas columnas parecen de fechas/).closest("p")).toHaveTextContent("conviértelas después en Limpiar");

    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ ...reviewed, dateConvention: "dmy" }} />);
    expect(screen.queryByText(/parecen de fechas/)).not.toBeInTheDocument();

    const excel = completeSchemaPreview(workbookInspection(workbook), { rowCount: 2, columns, schemaMismatch: null });
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={excel} />);
    expect(screen.queryByText(/parecen de fechas/)).not.toBeInTheDocument();
  });

  it("abre sola la interpretación de fechas con una columna con nombre de fecha, y respeta si el usuario la cierra", () => {
    const reviewedWith = (columns: Array<{ name: string; dataType: string }>, selectionId = delimitedSource.selectionId) => {
      const inspection = completeSchemaPreview(
        completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), delimitedHeaderReview),
        { rowCount: 2, columns, schemaMismatch: null },
      );
      if (inspection.kind !== "sheet") throw new Error("estado inesperado");
      return { ...inspection, source: { ...inspection.source, selectionId } };
    };
    const plain = reviewedWith([{ name: "id", dataType: "Int64" }, { name: "nombre", dataType: "String" }]);
    const dated = reviewedWith([{ name: "id", dataType: "Int64" }, { name: "fecha_alta", dataType: "String" }]);
    const options = () => screen.getByText("Interpretación de fechas y números (opcional)").closest("details") as HTMLDetailsElement;

    const view = render(<LoadPhase {...loadPhaseProps()} inspection={plain} />);
    expect(options()).not.toHaveAttribute("open");

    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={dated} />);
    expect(options()).toHaveAttribute("open");

    // The user closes it: a later render of the same review keeps it closed.
    options().open = false;
    fireEvent(options(), new Event("toggle"));
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ ...dated }} />);
    expect(options()).not.toHaveAttribute("open");

    // Another file starts with the default again.
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ ...dated, source: { ...dated.source, selectionId: "otro-archivo" } }} />);
    expect(options()).toHaveAttribute("open");
  });

  it("dice «Nada se carga» sin dataset y «Tu archivo actual no cambia» con uno", () => {
    const view = render(<LoadPhase {...loadPhaseProps()} inspection={workbookInspection(workbook)} />);
    expect(screen.getByRole("dialog")).toHaveTextContent("Nada se carga hasta que confirmes.");
    expect(screen.getByRole("dialog")).not.toHaveTextContent("Tu archivo actual");
    view.rerender(<LoadPhase {...loadPhaseProps()} datasetStatus={loaded} inspection={workbookInspection(workbook)} />);
    expect(screen.getByRole("dialog")).toHaveTextContent("Tu archivo actual no cambia hasta que confirmes.");
  });

  it("solo habla de la lectura por bloques con un archivo que la use", () => {
    const view = render(<LoadPhase {...loadPhaseProps()} />);
    expect(screen.getByText(/CSV · TSV · TXT · JSON · Parquet · Excel · ODS\./)).toBeInTheDocument();
    expect(screen.queryByText(/512 MiB|por bloques/)).not.toBeInTheDocument();
    const inspection = delimitedHeaderInspection(delimitedSource);
    if (inspection.kind !== "sheet") throw new Error("estado inesperado");
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={inspection} />);
    expect(screen.queryByText(/Este archivo se lee por bloques/)).not.toBeInTheDocument();
    const resourceEstimate = { ...delimitedSource.resourceEstimate, processingPath: "sourceBacked" as const };
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ ...inspection, source: { ...delimitedSource, resourceEstimate } }} />);
    expect(screen.getByText(/Este archivo se lee por bloques/).closest("details")).toHaveAttribute("open");
  });

  it("un aviso que llega después abre los detalles que se cerraron sin aviso", () => {
    const reviewed = completeSchemaPreview(
      completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), delimitedHeaderReview),
      { rowCount: 2, columns: delimitedHeaderReview.firstRow.columns, schemaMismatch: null },
    );
    if (reviewed.kind !== "sheet" || !reviewed.schemaPreview) throw new Error("estado inesperado");
    const view = render(<LoadPhase {...loadPhaseProps()} inspection={reviewed} />);
    const details = document.querySelector("details.sheet-import-options") as HTMLDetailsElement;
    details.open = true;
    fireEvent(details, new Event("toggle"));
    details.open = false;
    fireEvent(details, new Event("toggle"));
    const schemaPreview = { ...reviewed.schemaPreview, unconvertedColumns: [{ column: "id", convention: "number" as const, invalidCount: 1, example: "x" }] };
    view.rerender(<LoadPhase {...loadPhaseProps()} inspection={{ ...reviewed, schemaPreview }} />);
    expect(details).toHaveAttribute("open");
  });

  it("en una carga directa no abre el diálogo: avisa de la lectura y deja cancelar", () => {
    const onSheetAction = vi.fn();
    render(<LoadPhase {...loadPhaseProps({ onSheetAction })} inspection={directLoadInspection(delimitedHeaderInspection(delimitedSource))} />);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("comprobando su formato");
    expect(screen.getByRole("button", { name: "Comprobando el archivo…" })).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onSheetAction).toHaveBeenCalledWith({ kind: "cancelled" });
  });

  it("con un dataset cargado permite abrirlo de nuevo revisando la lectura", () => {
    const onReviewReading = vi.fn();
    const view = render(<LoadPhase {...loadPhaseProps({ onReviewReading })} />);
    expect(screen.queryByRole("button", { name: /Columnas mal leídas/ })).not.toBeInTheDocument();
    view.rerender(<LoadPhase {...loadPhaseProps({ onReviewReading })} datasetStatus={loaded} />);
    fireEvent.click(screen.getByRole("button", { name: "¿Columnas mal leídas? Ábrelo revisando la lectura" }));
    expect(onReviewReading).toHaveBeenCalledOnce();
  });

  it("deja los detalles cerrados sin avisos y los abre si hay algo que avisar", () => {
    const reviewed = completeSchemaPreview(
      completeDelimitedHeaderReview(delimitedHeaderInspection(delimitedSource), delimitedHeaderReview),
      { rowCount: 2, columns: delimitedHeaderReview.firstRow.columns, schemaMismatch: null },
    );
    if (reviewed.kind !== "sheet" || !reviewed.schemaPreview) throw new Error("estado inesperado");
    const details = () => document.querySelector("details.sheet-import-options") as HTMLDetailsElement;
    const open = (selectionId: string, inspection: typeof reviewed) => {
      cleanup();
      render(<LoadPhase {...loadPhaseProps()} inspection={{ ...inspection, source: { ...inspection.source, selectionId } }} />);
      return details().open;
    };
    expect(open("limpio", reviewed)).toBe(false);
    expect(open("desajuste", { ...reviewed, schemaPreview: { ...reviewed.schemaPreview, schemaMismatch: { code: "importProfileSchemaMismatch", missingColumns: ["a"], addedColumns: [], changedTypes: [] } } })).toBe(true);
    expect(open("texto", { ...reviewed, schemaPreview: { ...reviewed.schemaPreview, unconvertedColumns: [{ column: "id", convention: "number", invalidCount: 1, example: "x" }] } })).toBe(true);
    const comma = { ...delimitedHeaderReview, firstRow: { ...delimitedHeaderReview.firstRow, rows: [["12,5"]] } };
    expect(open("coma", { ...reviewed, headerReview: comma })).toBe(true);
    expect(screen.getByText(/Hay números con coma decimal/)).toBeInTheDocument();
  });
});
