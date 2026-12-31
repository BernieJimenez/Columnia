import "./load.css";

interface DirectLoadNoticeProps {
  fileName: string;
  onReview: () => void;
  onDismiss: () => void;
  /** false for Parquet and JSON, which have no header row to speak of. */
  headers?: boolean;
  /** Lines of a title above the table, which are not data. */
  titleLines?: number | undefined;
}

/** Says a file was opened without asking, with the way to correct how it was read. */
export function DirectLoadNotice({ fileName, onReview, onDismiss, headers = true, titleLines }: DirectLoadNoticeProps) {
  return (
    <div className="direct-load-notice" role="status">
      <p>Se abrió «{fileName}»{titleLines ? ` desde la línea ${titleLines + 1}: encima había un título` : headers ? " con la primera fila como encabezados" : ""}.</p>
      <button type="button" onClick={onReview}>Corregir la lectura</button>
      <button type="button" onClick={onDismiss}>Cerrar</button>
    </div>
  );
}
