//! «Diseñar el informe»: the pages Columnia can draw for Power BI. One plan
//! decides the visuals of a template; the preview fills it with the prepared
//! data and the project (`.pbip`: PBIR report and TMDL model) is written from
//! the same plan over the exported Parquet, so both show the same figures.

use super::*;
use chrono::Datelike;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const PAGE_WIDTH: u32 = 1280;
const PAGE_HEIGHT: u32 = 720;
const MARGIN: u32 = 24;
const GAP: u32 = 16;
const INNER_WIDTH: u32 = PAGE_WIDTH - 2 * MARGIN;
const INNER_HEIGHT: u32 = PAGE_HEIGHT - 2 * MARGIN;
/// Charts of categories a page holds.
const MAX_CATEGORIES: usize = 2;
/// Bars the preview draws; Power BI shows the rest by scrolling.
const PREVIEW_BARS: usize = 8;
const PREVIEW_ROWS: usize = 14;
const PREVIEW_SLICER_VALUES: usize = 6;
/// Columns of the detail table; every column stays available in Power BI.
const MAX_TABLE_COLUMNS: usize = 12;
/// The single table of the model. A fixed name never clashes with a file name.
const TABLE: &str = "Datos";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportTemplate {
    Summary,
    Evolution,
    Categories,
    Detail,
}

impl ReportTemplate {
    fn title(self) -> &'static str {
        match self {
            Self::Summary => "Resumen",
            Self::Evolution => "Evolución en el tiempo",
            Self::Categories => "Comparar categorías",
            Self::Detail => "Tabla de detalle",
        }
    }
}

/// What the charts measure.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ReportMetric {
    Rows,
    Sum { column: String },
    Average { column: String },
}

/// What the person chose; anything left out is proposed by Columnia.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportRequest {
    template: ReportTemplate,
    #[serde(default)]
    metric: Option<ReportMetric>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    categories: Option<Vec<String>>,
}

/// A complete design: what the preview drew and what the project will hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportDesign {
    template: ReportTemplate,
    metric: ReportMetric,
    date: Option<String>,
    categories: Vec<String>,
    table_columns: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPreview {
    design: ReportDesign,
    width: u32,
    height: u32,
    /// Empty when `unavailable` says what the template lacks.
    visuals: Vec<ReportVisual>,
    unavailable: Option<&'static str>,
    options: ReportOptions,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportOptions {
    measures: Vec<String>,
    dates: Vec<String>,
    categories: Vec<String>,
    /// Text columns that look like dates: Limpiar can turn them into dates.
    text_dates: Vec<String>,
    /// Text columns that hold numbers: as text, Power BI cannot add them up.
    text_numbers: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportVisual {
    id: String,
    title: String,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    content: VisualContent,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum VisualContent {
    Card {
        value: Option<f64>,
    },
    Bars {
        items: Vec<ReportPoint>,
        more_count: usize,
    },
    Columns {
        items: Vec<ReportPoint>,
        more_count: usize,
    },
    Line {
        items: Vec<ReportPoint>,
    },
    Slicer {
        values: Vec<Option<String>>,
        more_count: usize,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<Option<String>>>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportPoint {
    label: Option<String>,
    value: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerBiReport {
    folder_name: String,
    file_name: String,
    /// False when Power BI Desktop is not installed: the project is there to open later.
    opened: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Period {
    Day,
    Month,
    Quarter,
    Year,
}

impl Period {
    fn label(self) -> &'static str {
        match self {
            Self::Day => "día",
            Self::Month => "mes",
            Self::Quarter => "trimestre",
            Self::Year => "año",
        }
    }

    fn of(self, date: NaiveDate) -> String {
        match self {
            Self::Day => date.format("%Y-%m-%d").to_string(),
            Self::Month => date.format("%Y-%m").to_string(),
            Self::Quarter => format!("{:04} T{}", date.year(), date.month0() / 3 + 1),
            Self::Year => format!("{:04}", date.year()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Measure {
    Rows,
    Distinct(String),
    Sum(String),
    Average(String),
}

impl Measure {
    fn title(&self) -> String {
        match self {
            Self::Rows => "Filas".to_owned(),
            Self::Distinct(column) => format!("Valores distintos de {column}"),
            Self::Sum(column) => format!("Suma de {column}"),
            Self::Average(column) => format!("Promedio de {column}"),
        }
    }
}

impl From<&ReportMetric> for Measure {
    fn from(metric: &ReportMetric) -> Self {
        match metric {
            ReportMetric::Rows => Self::Rows,
            ReportMetric::Sum { column } => Self::Sum(column.clone()),
            ReportMetric::Average { column } => Self::Average(column.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum PlannedContent {
    Card(Measure),
    Bars {
        column: String,
        measure: Measure,
    },
    /// Columns by period, in date order.
    Columns {
        date: String,
        period: Period,
        measure: Measure,
    },
    Line {
        date: String,
        period: Period,
        measure: Measure,
    },
    Slicer(String),
    Table(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
struct PlannedVisual {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    content: PlannedContent,
}

impl PlannedVisual {
    fn title(&self) -> String {
        match &self.content {
            PlannedContent::Card(measure) => measure.title(),
            PlannedContent::Bars { column, measure } => format!("{} por {column}", measure.title()),
            PlannedContent::Columns {
                period, measure, ..
            }
            | PlannedContent::Line {
                period, measure, ..
            } => {
                format!("{} por {}", measure.title(), period.label())
            }
            PlannedContent::Slicer(column) => column.clone(),
            PlannedContent::Table(_) => "Detalle".to_owned(),
        }
    }
}

fn collect(plan: LazyFrame) -> Result<DataFrame, String> {
    plan.collect()
        .map_err(|error| format!("No se pudo calcular el informe: {error}"))
}

/// Column of days since 1970, the unit Polars stores dates in.
fn days(column: &str) -> Expr {
    col(column).cast(DataType::Date).cast(DataType::Int32)
}

fn date_of(day: i32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(1970, 1, 1)?.checked_add_signed(chrono::Duration::days(day.into()))
}

/// Power BI treats «Cali» and «cali» as one value, so the preview does too.
fn category_key(column: &str) -> Expr {
    col(column).cast(DataType::String).str().to_lowercase()
}

/// First and last day of a date column; `None` when it has no dates.
fn date_bounds(plan: &LazyFrame, column: &str) -> Result<Option<(i32, i32)>, String> {
    let frame = collect(plan.clone().select([
        days(column).min().alias("first"),
        days(column).max().alias("last"),
    ]))?;
    let day = |name: &str| {
        frame
            .column(name)
            .ok()
            .and_then(|column| column.i32().ok())
            .and_then(|column| column.get(0))
    };
    Ok(day("first").zip(day("last")))
}

fn line_period((first, last): (i32, i32)) -> Period {
    match last - first {
        ..=92 => Period::Day,
        93..=1_830 => Period::Month,
        _ => Period::Year,
    }
}

/// The visuals of a design, in reading order. Only the date range is read.
///
/// The inner error is what the template lacks to be drawn with these data.
fn plan_visuals(
    plan: &LazyFrame,
    design: &ReportDesign,
) -> Result<Result<Vec<PlannedVisual>, &'static str>, String> {
    let measure = Measure::from(&design.metric);
    let mut visuals = Vec::new();
    let mut place = |x, y, width, height, content| {
        visuals.push(PlannedVisual {
            x: MARGIN + x,
            y: MARGIN + y,
            width,
            height,
            content,
        });
    };
    let bars = |column: &String| PlannedContent::Bars {
        column: column.clone(),
        measure: measure.clone(),
    };
    let period = match design.date.as_deref() {
        Some(date) => date_bounds(plan, date)?.map(|bounds| (date.to_owned(), line_period(bounds))),
        None => None,
    };
    let line = period.as_ref().map(|(date, period)| PlannedContent::Line {
        date: date.clone(),
        period: *period,
        measure: measure.clone(),
    });
    let half = (INNER_WIDTH - GAP) / 2;
    match design.template {
        ReportTemplate::Summary => {
            let mut cards = vec![Measure::Rows];
            match &design.metric {
                ReportMetric::Rows => {
                    cards.extend(design.categories.iter().cloned().map(Measure::Distinct));
                }
                ReportMetric::Sum { column } | ReportMetric::Average { column } => {
                    cards.push(Measure::Sum(column.clone()));
                    cards.push(Measure::Average(column.clone()));
                }
            }
            let count = cards.len() as u32;
            let width = (INNER_WIDTH - GAP * (count - 1)) / count;
            for (index, card) in cards.into_iter().enumerate() {
                place(
                    index as u32 * (width + GAP),
                    0,
                    width,
                    128,
                    PlannedContent::Card(card),
                );
            }
            let mut charts = design.categories.iter().map(bars).collect::<Vec<_>>();
            if let Some(line) = line {
                charts.truncate(1);
                charts.push(line);
            }
            let top = 128 + GAP;
            let height = INNER_HEIGHT - top;
            let width = if charts.len() == 2 { half } else { INNER_WIDTH };
            for (index, chart) in charts.into_iter().enumerate() {
                place(index as u32 * (width + GAP), top, width, height, chart);
            }
        }
        ReportTemplate::Evolution => {
            let (Some(line), Some((date, period))) = (line, period) else {
                return Ok(Err(
                    "Esta variante necesita una columna de fecha con datos.",
                ));
            };
            let mut below = Vec::new();
            let coarser = match period {
                Period::Day => Some(Period::Month),
                Period::Month => Some(Period::Quarter),
                _ => None,
            };
            if let Some(period) = coarser {
                below.push(PlannedContent::Columns {
                    date,
                    period,
                    measure: measure.clone(),
                });
            }
            below.extend(design.categories.first().map(bars));
            let top_height = if below.is_empty() { INNER_HEIGHT } else { 376 };
            place(0, 0, INNER_WIDTH, top_height, line);
            let width = if below.len() == 2 { half } else { INNER_WIDTH };
            for (index, chart) in below.into_iter().enumerate() {
                let top = top_height + GAP;
                place(
                    index as u32 * (width + GAP),
                    top,
                    width,
                    INNER_HEIGHT - top,
                    chart,
                );
            }
        }
        ReportTemplate::Categories => {
            if design.categories.is_empty() {
                return Ok(Err(
                    "Esta variante necesita una columna con valores que se repitan.",
                ));
            }
            let count = design.categories.len() as u32;
            let height = (INNER_HEIGHT - GAP * (count - 1)) / count;
            for (index, column) in design.categories.iter().enumerate() {
                let top = index as u32 * (height + GAP);
                place(0, top, 264, height, PlannedContent::Slicer(column.clone()));
                place(
                    264 + GAP,
                    top,
                    INNER_WIDTH - 264 - GAP,
                    height,
                    bars(column),
                );
            }
        }
        ReportTemplate::Detail => {
            let count = design.categories.len() as u32;
            for (index, column) in design.categories.iter().enumerate() {
                let width = (INNER_WIDTH - GAP * (count - 1)) / count;
                place(
                    index as u32 * (width + GAP),
                    0,
                    width,
                    88,
                    PlannedContent::Slicer(column.clone()),
                );
            }
            let top = if count == 0 { 0 } else { 88 + GAP };
            let table = PlannedContent::Table(design.table_columns.clone());
            place(0, top, INNER_WIDTH, INNER_HEIGHT - top, table);
        }
    }
    Ok(Ok(visuals))
}

/// Rows, sum and count of numbers of a group: enough for every measure.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    rows: u64,
    sum: f64,
    numbers: u64,
}

impl Tally {
    fn add(&mut self, other: Self) {
        self.rows += other.rows;
        self.sum += other.sum;
        self.numbers += other.numbers;
    }

    /// `None` as Power BI's blank: a sum or average without any number.
    fn value(self, measure: &Measure) -> Option<f64> {
        let value = match measure {
            Measure::Rows | Measure::Distinct(_) => self.rows as f64,
            Measure::Sum(_) if self.numbers > 0 => self.sum,
            Measure::Average(_) if self.numbers > 0 => self.sum / self.numbers as f64,
            _ => return None,
        };
        value.is_finite().then_some(value)
    }
}

fn tally_expressions(measure: &Measure) -> [Expr; 3] {
    let number = match measure {
        Measure::Sum(column) | Measure::Average(column) => {
            col(column.as_str()).cast(DataType::Float64)
        }
        _ => lit(0.0),
    };
    [
        len().cast(DataType::UInt64).alias("rows"),
        number.clone().sum().alias("sum"),
        number.count().cast(DataType::UInt64).alias("numbers"),
    ]
}

fn tallies(frame: &DataFrame) -> Result<Vec<Tally>, String> {
    let read = || -> PolarsResult<Vec<Tally>> {
        let rows = frame.column("rows")?.u64()?;
        let sums = frame.column("sum")?.f64()?;
        let numbers = frame.column("numbers")?.u64()?;
        Ok((0..frame.height())
            .map(|index| Tally {
                rows: rows.get(index).unwrap_or(0),
                sum: sums.get(index).unwrap_or(0.0),
                numbers: numbers.get(index).unwrap_or(0),
            })
            .collect())
    };
    read().map_err(|error| format!("No se pudo calcular el informe: {error}"))
}

/// The measure of each value of `column`, largest first.
fn by_category(
    plan: &LazyFrame,
    column: &str,
    measure: &Measure,
) -> Result<Vec<ReportPoint>, String> {
    let label = col(column).cast(DataType::String).first().alias("label");
    let expressions = std::iter::once(label)
        .chain(tally_expressions(measure))
        .collect::<Vec<_>>();
    let frame = collect(
        plan.clone()
            .group_by([category_key(column).alias("key")])
            .agg(expressions),
    )?;
    let labels = frame
        .column("label")
        .and_then(|column| column.str().cloned())
        .map_err(|error| format!("No se pudo agrupar '{column}': {error}"))?;
    let mut points = labels
        .iter()
        .zip(tallies(&frame)?)
        .filter_map(|(label, tally)| {
            Some(ReportPoint {
                label: label.map(str::to_owned),
                value: tally.value(measure)?,
            })
        })
        .collect::<Vec<_>>();
    points.sort_by(|left, right| {
        right
            .value
            .total_cmp(&left.value)
            .then_with(|| left.label.cmp(&right.label))
    });
    Ok(points)
}

/// The measure of each period, in date order; rows without a date go under `None`.
fn by_period(
    plan: &LazyFrame,
    date: &str,
    period: Period,
    measure: &Measure,
) -> Result<Vec<ReportPoint>, String> {
    let frame = collect(
        plan.clone()
            .group_by([days(date).alias("day")])
            .agg(tally_expressions(measure)),
    )?;
    let day = frame
        .column("day")
        .and_then(|column| column.i32().cloned())
        .map_err(|error| format!("No se pudo leer la columna '{date}': {error}"))?;
    let mut periods = BTreeMap::<Option<String>, Tally>::new();
    for (day, tally) in day.iter().zip(tallies(&frame)?) {
        let label = day.and_then(date_of).map(|date| period.of(date));
        periods.entry(label).or_default().add(tally);
    }
    Ok(periods
        .into_iter()
        .filter_map(|(label, tally)| {
            Some(ReportPoint {
                label,
                value: tally.value(measure)?,
            })
        })
        .collect())
}

fn card_value(plan: &LazyFrame, measure: &Measure) -> Result<Option<f64>, String> {
    if let Measure::Distinct(column) = measure {
        let frame = collect(
            plan.clone().select([category_key(column)
                .n_unique()
                .cast(DataType::Float64)
                .alias("value")]),
        )?;
        return Ok(frame
            .column("value")
            .ok()
            .and_then(|value| value.f64().ok()?.get(0)));
    }
    let frame = collect(plan.clone().select(tally_expressions(measure)))?;
    Ok(tallies(&frame)?
        .first()
        .and_then(|tally| tally.value(measure)))
}

fn table_rows(plan: &LazyFrame, columns: &[String]) -> Result<Vec<Vec<Option<String>>>, String> {
    let cells = columns
        .iter()
        .map(|column| col(column.as_str()).cast(DataType::String))
        .collect::<Vec<_>>();
    let frame = collect(plan.clone().limit(PREVIEW_ROWS as IdxSize).select(cells))?;
    let read = columns
        .iter()
        .map(|column| {
            frame
                .column(column)
                .and_then(|column| column.str().cloned())
        })
        .collect::<PolarsResult<Vec<_>>>()
        .map_err(|error| format!("No se pudo leer la tabla del informe: {error}"))?;
    Ok((0..frame.height())
        .map(|row| {
            read.iter()
                .map(|column| column.get(row).map(str::to_owned))
                .collect()
        })
        .collect())
}

fn preview_content(plan: &LazyFrame, content: &PlannedContent) -> Result<VisualContent, String> {
    Ok(match content {
        PlannedContent::Card(measure) => VisualContent::Card {
            value: card_value(plan, measure)?,
        },
        PlannedContent::Bars { column, measure } => {
            let mut items = by_category(plan, column, measure)?;
            let more_count = items.len().saturating_sub(PREVIEW_BARS);
            items.truncate(PREVIEW_BARS);
            VisualContent::Bars { items, more_count }
        }
        PlannedContent::Columns {
            date,
            period,
            measure,
        } => VisualContent::Columns {
            items: by_period(plan, date, *period, measure)?,
            more_count: 0,
        },
        PlannedContent::Line {
            date,
            period,
            measure,
        } => VisualContent::Line {
            // A date axis has no place for rows without a date.
            items: by_period(plan, date, *period, measure)?
                .into_iter()
                .filter(|point| point.label.is_some())
                .collect(),
        },
        PlannedContent::Slicer(column) => {
            let mut values = by_category(plan, column, &Measure::Rows)?
                .into_iter()
                .map(|point| point.label)
                .collect::<Vec<_>>();
            values.sort();
            let more_count = values.len().saturating_sub(PREVIEW_SLICER_VALUES);
            values.truncate(PREVIEW_SLICER_VALUES);
            VisualContent::Slicer { values, more_count }
        }
        PlannedContent::Table(columns) => VisualContent::Table {
            columns: columns.clone(),
            rows: table_rows(plan, columns)?,
        },
    })
}

/// Names that say «add me up»; any other number (an age, a price) is averaged.
fn adds_up(column: &str) -> bool {
    let name = column.to_lowercase();
    [
        "total", "importe", "monto", "venta", "cantidad", "ingreso", "gasto", "coste", "costo",
        "unidades", "amount", "sales", "quantity", "revenue",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// The preview of a request over the prepared data, with every choice resolved.
pub(super) fn report_preview(
    plan: LazyFrame,
    profile: &DatasetProfile,
    request: ReportRequest,
) -> Result<ReportPreview, String> {
    let offered = explore::report_columns(&plan, profile, MAX_CATEGORIES)?;
    let check = |options: &[String], column: &String| {
        if options.contains(column) {
            Ok(())
        } else {
            Err(format!(
                "La columna '{column}' no se puede usar en este gráfico."
            ))
        }
    };
    let metric = match request.metric {
        Some(metric) => {
            if let ReportMetric::Sum { column } | ReportMetric::Average { column } = &metric {
                check(&offered.measures, column)?;
            }
            metric
        }
        None => match offered.automatic_measure {
            Some(column) if adds_up(&column) => ReportMetric::Sum { column },
            Some(column) => ReportMetric::Average { column },
            None => ReportMetric::Rows,
        },
    };
    if let Some(date) = request.date.as_ref() {
        check(&offered.dates, date)?;
    }
    let categories = match request.categories {
        Some(chosen) => {
            if chosen.len() > MAX_CATEGORIES {
                return Err(format!(
                    "Elige como máximo {MAX_CATEGORIES} columnas para comparar."
                ));
            }
            for column in &chosen {
                check(&offered.categories, column)?;
            }
            let mut unique = Vec::new();
            for column in chosen {
                if !unique.contains(&column) {
                    unique.push(column);
                }
            }
            unique
        }
        None => offered.automatic_categories,
    };
    let table_columns = profile
        .columns
        .iter()
        // A key tells rows apart in a table; personal data stay out.
        .filter(|column| {
            column.name != "_cambios"
                && matches!(column.privacy_signal.as_deref(), None | Some("identifier"))
        })
        .map(|column| column.name.clone())
        .take(MAX_TABLE_COLUMNS)
        .collect();
    let design = ReportDesign {
        template: request.template,
        metric,
        date: request.date.or(offered.automatic_date),
        categories,
        table_columns,
    };
    let (planned, unavailable) = match plan_visuals(&plan, &design)? {
        Ok(planned) => (planned, None),
        Err(reason) => (Vec::new(), Some(reason)),
    };
    let visuals = planned
        .into_iter()
        .enumerate()
        .map(|(index, visual)| {
            Ok(ReportVisual {
                id: visual_id(index),
                title: visual.title(),
                x: visual.x,
                y: visual.y,
                width: visual.width,
                height: visual.height,
                content: preview_content(&plan, &visual.content)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(ReportPreview {
        design,
        width: PAGE_WIDTH,
        height: PAGE_HEIGHT,
        visuals,
        unavailable,
        options: ReportOptions {
            measures: offered.measures,
            dates: offered.dates,
            categories: offered.categories,
            text_dates: offered.text_dates,
            text_numbers: offered.text_numbers,
        },
    })
}

fn visual_id(index: usize) -> String {
    format!("visual{:02}", index + 1)
}

/// How a column of the Parquet file enters the Power BI model.
struct ModelColumn {
    source: String,
    name: String,
    tmdl_type: &'static str,
    m_type: &'static str,
    format: Option<&'static str>,
}

/// Names of the model: Power BI ignores case and rejects repeated names.
#[derive(Default)]
struct ModelNames {
    taken: std::collections::HashSet<String>,
}

impl ModelNames {
    fn claim(&mut self, wanted: &str) -> String {
        let clean = wanted
            .chars()
            .map(|character| {
                if character.is_control() {
                    ' '
                } else {
                    character
                }
            })
            .collect::<String>();
        let clean = match clean.trim() {
            "" => "Columna",
            name => name,
        };
        let mut name = clean.to_owned();
        let mut copy = 2;
        while !self.taken.insert(name.to_lowercase()) {
            name = format!("{clean} ({copy})");
            copy += 1;
        }
        name
    }
}

/// TMDL type, Power Query type and format; `None` for types Power BI cannot hold.
fn model_type(data_type: &DataType) -> Option<(&'static str, &'static str, Option<&'static str>)> {
    Some(match data_type {
        DataType::String => ("string", "type text", None),
        DataType::Boolean => ("boolean", "type logical", None),
        DataType::Date => ("dateTime", "type date", Some("Short Date")),
        DataType::Datetime(_, _) => ("dateTime", "type datetime", Some("General Date")),
        DataType::Float32 | DataType::Float64 => ("double", "type number", None),
        data_type if data_type.is_integer() => ("int64", "Int64.Type", None),
        _ => return None,
    })
}

/// Text inside a Power Query string literal.
fn m_text(value: &str) -> String {
    let mut text = String::from("\"");
    for character in value.replace("#(", "#(#)(").chars() {
        match character {
            '"' => text.push_str("\"\""),
            '\n' => text.push_str("#(lf)"),
            '\r' => text.push_str("#(cr)"),
            '\t' => text.push_str("#(tab)"),
            other => text.push(other),
        }
    }
    text.push('"');
    text
}

fn tmdl_name(name: &str) -> String {
    format!("'{}'", name.replace('\'', "''"))
}

/// A TMDL text value: quoted only when it holds quotes.
fn tmdl_text(value: &str) -> String {
    if value.contains('"') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn dax_column(name: &str) -> String {
    format!("{TABLE}[{}]", name.replace(']', "]]"))
}

fn windows_path(path: &Path) -> String {
    let display = path.to_string_lossy();
    display
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .or_else(|| display.strip_prefix(r"\\?\").map(str::to_owned))
        .unwrap_or_else(|| display.into_owned())
}

/// The model (columns, measures and period columns) the visuals need.
struct Model {
    columns: Vec<ModelColumn>,
    measures: Vec<(Measure, String)>,
    periods: Vec<(String, Period, String)>,
    /// Row number: without it Power BI's table joins identical rows.
    row_number: Option<String>,
}

impl Model {
    fn new(schema: &Schema, visuals: &[PlannedVisual]) -> Self {
        let mut names = ModelNames::default();
        let columns = schema
            .iter()
            .filter_map(|(source, data_type)| {
                let (tmdl_type, m_type, format) = model_type(data_type)?;
                Some(ModelColumn {
                    source: source.to_string(),
                    name: names.claim(source),
                    tmdl_type,
                    m_type,
                    format,
                })
            })
            .collect::<Vec<_>>();
        let mut model = Self {
            columns,
            measures: Vec::new(),
            periods: Vec::new(),
            row_number: None,
        };
        for visual in visuals {
            match &visual.content {
                PlannedContent::Card(measure) | PlannedContent::Bars { measure, .. } => {
                    model.add_measure(&mut names, measure);
                }
                PlannedContent::Columns {
                    date,
                    period,
                    measure,
                }
                | PlannedContent::Line {
                    date,
                    period,
                    measure,
                } => {
                    model.add_measure(&mut names, measure);
                    if !model
                        .periods
                        .iter()
                        .any(|(column, known, _)| column == date && known == period)
                    {
                        let name = names.claim(&format!("{date} ({})", period.label()));
                        model.periods.push((date.clone(), *period, name));
                    }
                }
                PlannedContent::Table(_) => model.row_number = Some(names.claim("N.º de fila")),
                PlannedContent::Slicer(_) => {}
            }
        }
        model
    }

    fn add_measure(&mut self, names: &mut ModelNames, measure: &Measure) {
        if !self.measures.iter().any(|(known, _)| known == measure) {
            self.measures
                .push((measure.clone(), names.claim(&measure.title())));
        }
    }

    fn column(&self, source: &str) -> Result<&ModelColumn, String> {
        self.columns
            .iter()
            .find(|column| column.source == source)
            .ok_or_else(|| format!("La columna '{source}' no está en la copia exportada. Vuelve a diseñar el informe."))
    }

    fn measure_name(&self, measure: &Measure) -> &str {
        self.measures
            .iter()
            .find(|(known, _)| known == measure)
            .map_or("", |(_, name)| name)
    }

    fn period_name(&self, date: &str, period: Period) -> &str {
        self.periods
            .iter()
            .find(|(column, known, _)| column == date && *known == period)
            .map_or("", |(_, _, name)| name)
    }

    /// The table of the model: measures, columns and the query over the Parquet file.
    fn tmdl(&self, parquet: &str) -> Result<String, String> {
        let mut text = format!("table {TABLE}\n\n");
        for (measure, name) in &self.measures {
            let (expression, format) = match measure {
                Measure::Rows => (format!("COUNTROWS({TABLE})"), "#,0"),
                Measure::Distinct(column) => (
                    format!("DISTINCTCOUNT({})", dax_column(&self.column(column)?.name)),
                    "#,0",
                ),
                Measure::Sum(column) | Measure::Average(column) => {
                    let column = self.column(column)?;
                    if !matches!(column.tmdl_type, "int64" | "double") {
                        return Err(format!(
                            "La columna '{}' no es numérica en la copia exportada.",
                            column.source
                        ));
                    }
                    let sum = matches!(measure, Measure::Sum(_));
                    let format = if sum && column.tmdl_type == "int64" {
                        "#,0"
                    } else {
                        "#,0.00"
                    };
                    let function = if sum { "SUM" } else { "AVERAGE" };
                    (format!("{function}({})", dax_column(&column.name)), format)
                }
            };
            let _ = write!(
                text,
                "\tmeasure {} = {expression}\n\t\tformatString: {format}\n\n",
                tmdl_name(name)
            );
        }
        if let Some(name) = &self.row_number {
            let _ = write!(
                text,
                "\tcolumn {}\n\t\tdataType: int64\n\t\tformatString: 0\n\t\tsummarizeBy: none\n\t\tsourceColumn: {}\n\n",
                tmdl_name(name),
                tmdl_text(name)
            );
        }
        for column in &self.columns {
            let _ = write!(
                text,
                "\tcolumn {}\n\t\tdataType: {}\n",
                tmdl_name(&column.name),
                column.tmdl_type
            );
            if let Some(format) = column.format {
                let _ = writeln!(text, "\t\tformatString: {format}");
            }
            let _ = write!(
                text,
                "\t\tsummarizeBy: none\n\t\tsourceColumn: {}\n\n",
                tmdl_text(&column.name)
            );
        }
        for (date, period, name) in &self.periods {
            let column = self.column(date)?;
            if column.tmdl_type != "dateTime" {
                return Err(format!(
                    "La columna '{date}' no es una fecha en la copia exportada."
                ));
            }
            let date = dax_column(&column.name);
            // Without the guard a blank date would become 1899.
            let (value, data_type, format) = match period {
                Period::Day => (
                    format!("DATE(YEAR({date}), MONTH({date}), DAY({date}))"),
                    "dateTime",
                    Some("Short Date"),
                ),
                Period::Month if self.uses_month_axis() => (
                    format!("DATE(YEAR({date}), MONTH({date}), 1)"),
                    "dateTime",
                    Some("mmm yyyy"),
                ),
                Period::Month => (
                    format!("YEAR({date}) & \"-\" & FORMAT(MONTH({date}), \"00\")"),
                    "string",
                    None,
                ),
                Period::Quarter => (
                    format!("YEAR({date}) & \" T\" & QUARTER({date})"),
                    "string",
                    None,
                ),
                Period::Year => (format!("YEAR({date})"), "int64", Some("0")),
            };
            let _ = write!(
                text,
                "\tcolumn {} = IF(ISBLANK({date}), BLANK(), {value})\n\t\tdataType: {data_type}\n",
                tmdl_name(name)
            );
            if let Some(format) = format {
                let _ = writeln!(text, "\t\tformatString: {format}");
            }
            text.push_str("\t\tsummarizeBy: none\n\n");
        }
        let sources = self
            .columns
            .iter()
            .map(|column| m_text(&column.source))
            .collect::<Vec<_>>();
        let renames = self
            .columns
            .iter()
            .filter(|column| column.source != column.name)
            .map(|column| format!("{{{}, {}}}", m_text(&column.source), m_text(&column.name)))
            .collect::<Vec<_>>();
        let types = self
            .columns
            .iter()
            .map(|column| format!("{{{}, {}}}", m_text(&column.name), column.m_type))
            .collect::<Vec<_>>();
        let mut steps = vec![
            format!(
                "Origen = Parquet.Document(File.Contents({}))",
                m_text(parquet)
            ),
            format!(
                "Columnas = Table.SelectColumns(Origen, {{{}}})",
                sources.join(", ")
            ),
            format!(
                "Nombres = Table.RenameColumns(Columnas, {{{}}})",
                renames.join(", ")
            ),
            format!(
                "Tipos = Table.TransformColumnTypes(Nombres, {{{}}})",
                types.join(", ")
            ),
        ];
        let mut last = "Tipos";
        if let Some(name) = &self.row_number {
            steps.push(format!(
                "Numeradas = Table.AddIndexColumn(Tipos, {}, 1, 1, Int64.Type)",
                m_text(name)
            ));
            last = "Numeradas";
        }
        let _ = write!(
            text,
            "\tpartition {TABLE} = m\n\t\tmode: import\n\t\tsource =\n\t\t\t\tlet\n"
        );
        let _ = writeln!(text, "\t\t\t\t    {}", steps.join(",\n\t\t\t\t    "));
        let _ = write!(text, "\t\t\t\tin\n\t\t\t\t    {last}\n");
        Ok(text)
    }

    /// Months are dates on a line and text on columns; a page never has both.
    fn uses_month_axis(&self) -> bool {
        !self
            .periods
            .iter()
            .any(|(_, period, _)| *period == Period::Day)
    }
}

fn literal(value: &str) -> serde_json::Value {
    serde_json::json!({ "expr": { "Literal": { "Value": value } } })
}

fn text_literal(value: &str) -> serde_json::Value {
    literal(&format!("'{}'", value.replace('\'', "''")))
}

const FABRIC_SCHEMAS: &str = "https://developer.microsoft.com/json-schemas/fabric/";

fn report_schema(name: &str) -> String {
    format!("{FABRIC_SCHEMAS}item/report/definition/{name}/schema.json")
}

/// One visual of the page as a PBIR `visual.json`.
fn visual_document(
    index: usize,
    visual: &PlannedVisual,
    model: &Model,
) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let field = |kind: &str, name: &str| json!({ kind: { "Expression": { "SourceRef": { "Entity": TABLE } }, "Property": name } });
    let projection = |kind: &str, name: &str| {
        let mut value = json!({
            "field": field(kind, name),
            "queryRef": format!("{TABLE}.{name}"),
            "nativeQueryRef": name,
        });
        if kind == "Column" {
            value["active"] = json!(true);
        }
        value
    };
    let sorted = |kind: &str, name: &str, direction: &str| json!({ "sort": [{ "field": field(kind, name), "direction": direction }], "isDefaultSort": false });
    let chart = |visual_type: &str,
                 category: &str,
                 measure: &Measure,
                 sort: serde_json::Value,
                 categorical: bool| {
        let measure = model.measure_name(measure);
        let mut objects = json!({});
        if categorical {
            objects["categoryAxis"] =
                json!([{ "properties": { "axisType": text_literal("Categorical") } }]);
        }
        json!({
            "visualType": visual_type,
            "query": {
                "queryState": {
                    "Category": { "projections": [projection("Column", category)] },
                    "Y": { "projections": [projection("Measure", measure)] },
                },
                "sortDefinition": sort,
            },
            "objects": objects,
        })
    };
    let mut body = match &visual.content {
        PlannedContent::Card(measure) => json!({
            "visualType": "card",
            "query": { "queryState": { "Values": {
                "projections": [projection("Measure", model.measure_name(measure))]
            } } },
            "objects": {
                // The figure in full, and its name only once (in the title).
                "labels": [{ "properties": { "labelDisplayUnits": literal("1D") } }],
                "categoryLabels": [{ "properties": { "show": literal("false") } }],
            },
        }),
        PlannedContent::Bars { column, measure } => {
            let sort = sorted("Measure", model.measure_name(measure), "Descending");
            chart(
                "clusteredBarChart",
                &model.column(column)?.name,
                measure,
                sort,
                true,
            )
        }
        PlannedContent::Columns {
            date,
            period,
            measure,
        } => {
            let name = model.period_name(date, *period);
            chart(
                "clusteredColumnChart",
                name,
                measure,
                sorted("Column", name, "Ascending"),
                true,
            )
        }
        PlannedContent::Line {
            date,
            period,
            measure,
        } => {
            let name = model.period_name(date, *period);
            chart(
                "lineChart",
                name,
                measure,
                sorted("Column", name, "Ascending"),
                false,
            )
        }
        PlannedContent::Slicer(column) => {
            let mode = if visual.height < 120 {
                "Dropdown"
            } else {
                "Basic"
            };
            json!({
                "visualType": "slicer",
                "query": { "queryState": { "Values": {
                    "projections": [projection("Column", &model.column(column)?.name)]
                } } },
                "objects": {
                    "data": [{ "properties": { "mode": text_literal(mode) } }],
                    "header": [{ "properties": { "show": literal("false") } }],
                },
            })
        }
        PlannedContent::Table(columns) => {
            let row_number = model.row_number.as_deref().unwrap_or_default();
            let names = columns
                .iter()
                .filter_map(|column| model.column(column).ok())
                .map(|column| projection("Column", &column.name));
            json!({
                "visualType": "tableEx",
                "query": {
                    "queryState": { "Values": {
                        "projections": std::iter::once(projection("Column", row_number)).chain(names).collect::<Vec<_>>()
                    } },
                    "sortDefinition": sorted("Column", row_number, "Ascending"),
                },
            })
        }
    };
    body["visualContainerObjects"] = json!({
        "title": [{ "properties": { "show": literal("true"), "text": text_literal(&visual.title()) } }]
    });
    body["drillFilterOtherVisuals"] = json!(true);
    Ok(json!({
        "$schema": report_schema("visualContainer/2.0.0"),
        "name": visual_id(index),
        "position": {
            "x": visual.x, "y": visual.y, "z": index * 1000,
            "width": visual.width, "height": visual.height, "tabOrder": index * 1000,
        },
        "visual": body,
    }))
}

/**
 * Power BI cuts a line's axis to its own range, so a flat series looks like a
 * collapse. The preview starts at zero; the project pins the same edge, which
 * is the top one when every value is negative.
 */
fn zero_edge(plan: &LazyFrame, content: &PlannedContent) -> Result<Option<&'static str>, String> {
    if !matches!(content, PlannedContent::Line { .. }) {
        return Ok(None);
    }
    let VisualContent::Line { items } = preview_content(plan, content)? else {
        return Ok(None);
    };
    Ok(if items.iter().all(|point| point.value >= 0.0) {
        Some("start")
    } else if items.iter().all(|point| point.value <= 0.0) {
        Some("end")
    } else {
        None
    })
}

fn random_uuid() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| format!("No se pudo preparar el informe: {error}"))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// Every file of the project, by path relative to its folder.
fn project_files(
    design: &ReportDesign,
    parquet: &Path,
    name: &str,
) -> Result<Vec<(String, String)>, String> {
    use serde_json::json;
    let mut plan = parquet_scan(parquet)?;
    let schema = plan
        .collect_schema()
        .map_err(|error| format!("No se pudo leer la copia exportada: {error}"))?;
    if design.categories.len() > MAX_CATEGORIES || design.table_columns.len() > MAX_TABLE_COLUMNS {
        return Err("El diseño del informe no es válido.".to_owned());
    }
    let measured = match &design.metric {
        ReportMetric::Rows => None,
        ReportMetric::Sum { column } | ReportMetric::Average { column } => Some(column),
    };
    for column in design.categories.iter().chain(&design.date).chain(measured) {
        if !schema.contains(column) {
            return Err(format!(
                "La columna '{column}' no está en la copia exportada. Vuelve a diseñar el informe."
            ));
        }
    }
    let visuals = plan_visuals(&plan, design)??;
    let model = Model::new(&schema, &visuals);

    let mut files = Vec::new();
    let mut add = |path: String, value: serde_json::Value| -> Result<(), String> {
        let text = serde_json::to_string_pretty(&value)
            .map_err(|error| format!("No se pudo preparar el informe: {error}"))?;
        files.push((path, text));
        Ok(())
    };
    add(
        format!("{name}.pbip"),
        json!({
            "$schema": format!("{FABRIC_SCHEMAS}pbip/pbipProperties/1.0.0/schema.json"),
            "version": "1.0",
            "artifacts": [{ "report": { "path": "Informe.Report" } }],
            "settings": { "enableAutoRecovery": true },
        }),
    )?;
    for kind in ["Report", "SemanticModel"] {
        add(
            format!("Informe.{kind}/.platform"),
            json!({
                "$schema": format!("{FABRIC_SCHEMAS}gitIntegration/platformProperties/2.0.0/schema.json"),
                "metadata": { "type": kind, "displayName": name },
                "config": { "version": "2.0", "logicalId": random_uuid()? },
            }),
        )?;
    }
    add(
        "Informe.Report/definition.pbir".to_owned(),
        json!({
            "$schema": format!("{FABRIC_SCHEMAS}item/report/definitionProperties/2.0.0/schema.json"),
            "version": "4.0",
            "datasetReference": { "byPath": { "path": "../Informe.SemanticModel" } },
        }),
    )?;
    add(
        "Informe.Report/definition/version.json".to_owned(),
        json!({ "$schema": report_schema("versionMetadata/1.0.0"), "version": "2.0.0" }),
    )?;
    add(
        "Informe.Report/definition/report.json".to_owned(),
        json!({
            "$schema": report_schema("report/3.0.0"),
            "themeCollection": { "baseTheme": {
                "name": "CY24SU10",
                "reportVersionAtImport": { "visual": "1.8.95", "report": "2.0.95", "page": "1.3.95" },
                "type": "SharedResources",
            } },
            "settings": { "useStylableVisualContainerHeader": true },
        }),
    )?;
    add(
        "Informe.Report/definition/pages/pages.json".to_owned(),
        json!({
            "$schema": report_schema("pagesMetadata/1.0.0"),
            "pageOrder": ["pagina1"],
            "activePageName": "pagina1",
        }),
    )?;
    add(
        "Informe.Report/definition/pages/pagina1/page.json".to_owned(),
        json!({
            "$schema": report_schema("page/2.0.0"),
            "name": "pagina1",
            "displayName": design.template.title(),
            "displayOption": "FitToPage",
            "height": PAGE_HEIGHT,
            "width": PAGE_WIDTH,
        }),
    )?;
    for (index, visual) in visuals.iter().enumerate() {
        let mut document = visual_document(index, visual, &model)?;
        if let Some(edge) = zero_edge(&plan, &visual.content)? {
            document["visual"]["objects"]["valueAxis"] =
                json!([{ "properties": { edge: literal("0D") } }]);
        }
        add(
            format!(
                "Informe.Report/definition/pages/pagina1/visuals/{}/visual.json",
                visual_id(index)
            ),
            document,
        )?;
    }
    add(
        "Informe.SemanticModel/definition.pbism".to_owned(),
        json!({
            "$schema": format!("{FABRIC_SCHEMAS}item/semanticModel/definitionProperties/1.0.0/schema.json"),
            "version": "4.2",
            "settings": {},
        }),
    )?;
    let definition = "Informe.SemanticModel/definition";
    files.push((
        format!("{definition}/database.tmdl"),
        "database\n\tcompatibilityLevel: 1600\n".to_owned(),
    ));
    files.push((
        format!("{definition}/model.tmdl"),
        format!(
            "model Model\n\tculture: es-ES\n\tdefaultPowerBIDataSourceVersion: powerBI_V3\n\tsourceQueryCulture: es-ES\n\nannotation __PBI_TimeIntelligenceEnabled = 0\n\nref table {TABLE}\n"
        ),
    ));
    files.push((
        format!("{definition}/tables/{TABLE}.tmdl"),
        model.tmdl(&windows_path(parquet))?,
    ));
    Ok(files)
}

/// Writes the project in a new folder beside the export and returns its
/// `.pbip`. A folder the person already has is never touched.
pub(super) fn write_report_project(
    export: &Path,
    design: &ReportDesign,
) -> Result<PathBuf, String> {
    let export = canonicalize_existing_file(export, "la última exportación")
        .map_err(|_| "La última exportación ya no está disponible.".to_owned())?;
    if !export
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("parquet"))
    {
        return Err("El informe diseñado necesita una copia en formato Parquet.".to_owned());
    }
    let name = export
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "datos".to_owned());
    let files = project_files(design, &export, &name)?;
    // Neither Explorer nor Power BI opens a path with the verbatim prefix.
    let shown = PathBuf::from(windows_path(&export));
    let parent = shown
        .parent()
        .ok_or_else(|| "La carpeta de la exportación no está disponible.".to_owned())?;
    let mut copy = 1;
    let folder = loop {
        let folder = parent.join(match copy {
            1 => format!("{name}-informe"),
            copy => format!("{name}-informe-{copy}"),
        });
        match fs::create_dir(&folder) {
            Ok(()) => break folder,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && copy < 1_000 => {
                copy += 1
            }
            Err(error) => return Err(format!("No se pudo crear la carpeta del informe: {error}")),
        }
    };
    let write = || -> std::io::Result<()> {
        for (path, text) in &files {
            let path = folder.join(path);
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }
            fs::write(path, text)?;
        }
        Ok(())
    };
    if let Err(error) = write() {
        // Created just above, so nothing of the person's is inside.
        let _ = fs::remove_dir_all(&folder);
        return Err(format!("No se pudo guardar el informe: {error}"));
    }
    Ok(folder.join(format!("{name}.pbip")))
}

pub(super) fn report_result(project: &Path, opened: bool) -> PowerBiReport {
    let name = |path: Option<&std::ffi::OsStr>| {
        path.map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    PowerBiReport {
        folder_name: name(project.parent().and_then(Path::file_name)),
        file_name: name(project.file_name()),
        opened,
    }
}
