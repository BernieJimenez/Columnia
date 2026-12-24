import { useEffect, useState } from "react";

import type { OperationProgress } from "../bridge";

interface OperationProgressViewProps {
  progress: OperationProgress;
  cancellation:
    | { kind: "available"; onCancel: () => void; error?: string }
    | { kind: "requested" };
}

const OPERATION_TITLES: Record<OperationProgress["operation"], string> = {
  load: "Cargando dataset",
  profile: "Analizando calidad",
  prepare: "Aplicando cambios",
  export: "Exportando dataset",
};

function formatElapsed(seconds: number) {
  const minutes = Math.floor(seconds / 60);
  const remainingSeconds = seconds % 60;
  return `${minutes.toString().padStart(2, "0")}:${remainingSeconds.toString().padStart(2, "0")}`;
}

export function OperationProgressView({
  progress,
  cancellation,
}: OperationProgressViewProps) {
  const [elapsedSeconds, setElapsedSeconds] = useState(0);
  const title = OPERATION_TITLES[progress.operation];
  const percent = Math.round(Math.min(100, Math.max(0, progress.percent)));
  const isCancelling = cancellation.kind === "requested";
  const titleId = `operation-progress-title-${progress.operation}`;

  // FUN-44: the clock belongs to the operation; asking to cancel keeps it
  // running, because cancelling a long operation can take a while too.
  useEffect(() => {
    setElapsedSeconds(0);
    const startedAt = Date.now();
    const timer = window.setInterval(() => {
      setElapsedSeconds(Math.max(0, Math.floor((Date.now() - startedAt) / 1000)));
    }, 1000);
    return () => window.clearInterval(timer);
    // A new operation restarts the elapsed time.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [progress.operation]);

  return (
    <>
      <p className="visually-hidden" role="status" aria-live="polite" aria-atomic="true">
        {isCancelling
          ? `Cancelación solicitada. ${title}: ${progress.stage}.`
          : `${title}: ${progress.stage}.`}
      </p>
      <section
        className={`operation-progress${isCancelling ? " operation-progress--cancelling" : ""}`}
        role="region"
        aria-busy={!isCancelling}
        aria-labelledby={titleId}
      >
        <div className="operation-progress__line">
          <h3 id={titleId}>{title}</h3>
          <span className="operation-progress__stage">{isCancelling ? "Cancelación solicitada" : progress.stage}</span>
          <span className="operation-progress__elapsed" aria-label={`Tiempo transcurrido: ${formatElapsed(elapsedSeconds)}`}>
            {formatElapsed(elapsedSeconds)}
          </span>
          <strong className="operation-progress__percent">{percent}%</strong>
          <button
            type="button"
            onClick={cancellation.kind === "available" ? cancellation.onCancel : undefined}
            disabled={isCancelling}
          >
            {isCancelling ? "Cancelando…" : "Cancelar"}
          </button>
        </div>

        {cancellation.kind === "available" && cancellation.error && (
          <p className="notice notice--error" role="alert">
            No se pudo solicitar la cancelación: {cancellation.error}
          </p>
        )}

        <progress
          aria-label={`Progreso: ${progress.stage}`}
          aria-valuetext={`${progress.stage}: ${percent}%`}
          max={100}
          value={percent}
        />
      </section>
    </>
  );
}
