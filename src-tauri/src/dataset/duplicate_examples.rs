//! A few real repeated rows with how many times each one appears, so the
//! person can tell a copy from two real lines before removing duplicates.

use super::*;

const MAX_EXAMPLES: usize = 3;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateExample {
    pub(super) values: Vec<Option<String>>,
    pub(super) count: usize,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateExamples {
    pub(super) columns: Vec<String>,
    pub(super) rows: Vec<DuplicateExample>,
}

/// An internal column name that no column of `columns` has.
fn internal_name(columns: &[String], base: &str) -> String {
    let mut name = base.to_owned();
    while columns
        .iter()
        .any(|column| column.eq_ignore_ascii_case(&name))
    {
        name.push('_');
    }
    name
}

fn column_names(frame: &DataFrame) -> Vec<String> {
    frame
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect()
}

pub(super) fn frame_duplicate_examples(frame: &DataFrame) -> Result<DuplicateExamples, String> {
    let columns = column_names(frame);
    let error = |error: PolarsError| format!("No se pudieron leer las filas repetidas: {error}");
    let times = internal_name(&columns, "__columnia_times");
    let keys = columns
        .iter()
        .map(|name| col(name.as_str()))
        .collect::<Vec<_>>();
    let repeated = frame
        .clone()
        .lazy()
        .group_by_stable(keys)
        .agg([len().alias(times.as_str())])
        .filter(col(times.as_str()).gt(lit(1)))
        .limit(MAX_EXAMPLES as IdxSize)
        .collect()
        .map_err(error)?;
    let counts = repeated
        .column(&times)
        .and_then(|column| column.cast(&DataType::UInt64))
        .map_err(error)?;
    let counts = counts.u64().map_err(error)?;
    let rows = (0..repeated.height())
        .map(|row| {
            let values = columns
                .iter()
                .map(|name| {
                    repeated
                        .column(name)
                        .and_then(|column| column.get(row))
                        .map(preview_value)
                        .map_err(error)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(DuplicateExample {
                values,
                count: counts.get(row).unwrap_or(0) as usize,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(DuplicateExamples { columns, rows })
}

/// The same for a large file: one DuckDB grouping, in file order.
pub(super) fn file_duplicate_examples(
    schema: &DataFrame,
    path: &Path,
    format: crate::duckdb_query::DuckDbFileFormat,
) -> Result<DuplicateExamples, String> {
    let columns = column_names(schema);
    let order = duckdb_identifier(&internal_name(&columns, "__columnia_row_order"));
    let times = duckdb_identifier(&internal_name(&columns, "__columnia_times"));
    let keys = columns
        .iter()
        .map(|name| duckdb_identifier(name))
        .collect::<Vec<_>>()
        .join(", ");
    let spec = crate::duckdb_query::DuckDbQuerySpec {
        bounded_query: format!(
            "SELECT {keys}, count(*) AS {times} FROM (SELECT dataset.*, ROW_NUMBER() OVER () AS {order} FROM dataset) AS ordered GROUP BY {keys} HAVING count(*) > 1 ORDER BY min({order}) LIMIT {MAX_EXAMPLES}"
        ),
        // Only used to check the offset and size the result.
        count_query: format!("SELECT CAST({MAX_EXAMPLES} AS BIGINT)"),
        offset: 0,
        limit: MAX_EXAMPLES,
        dataset_view_query: None,
        current_order_column: None,
        compared_order_column: None,
    };
    let result =
        crate::duckdb_query::execute_duckdb_query_from_file(path, format, None, &spec, || false)?;
    let rows = result
        .rows
        .into_iter()
        .map(|mut values| {
            let count = values
                .pop()
                .flatten()
                .and_then(|count| count.parse().ok())
                .unwrap_or(0);
            DuplicateExample { values, count }
        })
        .collect();
    Ok(DuplicateExamples { columns, rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected() -> DuplicateExamples {
        let row = |a: &str, b: &str, count| DuplicateExample {
            values: vec![Some(a.to_owned()), Some(b.to_owned())],
            count,
        };
        DuplicateExamples {
            columns: vec!["Invoice No".to_owned(), "Qty".to_owned()],
            rows: vec![row("a", "1", 3), row("b", "2", 2)],
        }
    }

    #[test]
    fn memory_and_file_give_the_same_repeated_rows() {
        let frame = df!(
            "Invoice No" => ["a", "b", "c", "a", "b", "a"],
            "Qty" => ["1", "2", "3", "1", "2", "1"],
        )
        .unwrap();
        assert_eq!(frame_duplicate_examples(&frame).unwrap(), expected());

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("input.parquet");
        ParquetWriter::new(File::create(&path).unwrap())
            .finish(&mut frame.clone())
            .unwrap();
        let found = file_duplicate_examples(
            &frame.clear(),
            &path,
            crate::duckdb_query::DuckDbFileFormat::Parquet,
        )
        .unwrap();
        assert_eq!(found, expected());
    }
}
