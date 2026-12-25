import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { MoreMenu, type MoreMenuGroup } from "./MoreMenu";

type Item = "graficos" | "historial";
const groups: MoreMenuGroup<Item>[] = [
  { title: "Ver", items: [{ id: "graficos", label: "Gráficos", icon: "chart" }] },
  { title: "Cambiar", items: [{ id: "historial", label: "Historial", icon: "history" }] },
];

afterEach(cleanup);

function setup(disabled: (id: Item) => boolean = () => false) {
  const onSelect = vi.fn();
  const { container } = render(<MoreMenu groups={groups} disabled={disabled} onSelect={onSelect} />);
  const details = container.querySelector("details")!;
  const summary = container.querySelector("summary")!;
  return { onSelect, details, summary };
}

describe("menú «Más»", () => {
  it("empieza cerrado, agrupa las herramientas y se cierra al elegir, con el foco en «Más»", () => {
    const { onSelect, details, summary } = setup();
    expect(details.open).toBe(false);
    fireEvent.click(summary);
    expect(details.open).toBe(true);
    expect(screen.getByRole("group", { name: "Cambiar" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Historial" }));
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("historial");
    expect(details.open).toBe(false);
    expect(summary).toHaveFocus();
  });

  it("se cierra con Esc sin elegir nada", () => {
    const { onSelect, details, summary } = setup();
    fireEvent.click(summary);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(details.open).toBe(false);
    expect(summary).toHaveFocus();
    expect(onSelect).not.toHaveBeenCalled();
  });

  it("no ejecuta una herramienta bloqueada y dice por qué", () => {
    const { onSelect, summary } = setup((id) => id === "historial");
    fireEvent.click(summary);
    const blocked = screen.getByRole("button", { name: "Historial" });
    expect(blocked).toHaveAttribute("aria-disabled", "true");
    expect(blocked).toHaveAttribute("aria-describedby", "busy-reason");
    fireEvent.click(blocked);
    expect(onSelect).not.toHaveBeenCalled();
  });
});
