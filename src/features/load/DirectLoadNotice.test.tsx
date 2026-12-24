import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DirectLoadNotice } from "./DirectLoadNotice";

afterEach(cleanup);

describe("DirectLoadNotice", () => {
  it("dice cómo se abrió el archivo y permite corregir o cerrar", () => {
    const onReview = vi.fn();
    const onDismiss = vi.fn();
    render(<DirectLoadNotice fileName="ventas.csv" onReview={onReview} onDismiss={onDismiss} />);
    expect(screen.getByRole("status")).toHaveTextContent("Se abrió «ventas.csv» con la primera fila como encabezados.");
    fireEvent.click(screen.getByRole("button", { name: "Corregir la lectura" }));
    fireEvent.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(onReview).toHaveBeenCalledOnce();
    expect(onDismiss).toHaveBeenCalledOnce();
  });

  it("omite los encabezados para Parquet y JSON", () => {
    render(<DirectLoadNotice fileName="ventas.parquet" headers={false} onReview={() => undefined} onDismiss={() => undefined} />);
    expect(screen.getByRole("status")).toHaveTextContent("Se abrió «ventas.parquet».");
    expect(screen.queryByText(/encabezados/)).not.toBeInTheDocument();
  });
});
