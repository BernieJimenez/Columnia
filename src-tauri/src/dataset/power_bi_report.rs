//! «Diseñar el informe»: the pages Columnia can draw for Power BI. One plan
//! decides the visuals of a template; the preview fills it with the prepared
//! data and the project (`.pbip`: PBIR report and TMDL model) is written from
//! the same plan over the exported Parquet, so both show the same figures.

use super::report_words::{split, words};
use super::*;
use chrono::Datelike;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const PAGE_WIDTH: u32 = 1280;
const PAGE_HEIGHT: u32 = 720;
const MARGIN: u32 = 24;
const GAP: u32 = 16;
const INNER_WIDTH: u32 = PAGE_WIDTH - 2 * MARGIN;
/// The coloured band with the name of the page.
const HEADER_HEIGHT: u32 = 64;
const BODY_TOP: u32 = HEADER_HEIGHT + GAP;
const BODY_HEIGHT: u32 = PAGE_HEIGHT - BODY_TOP - MARGIN;
/// Parts a ring can show and still be read at a glance.
const SHARE_PARTS: std::ops::RangeInclusive<usize> = 3..=6;

/// The colours a report can take. The preview receives them from here, so the
/// project and the page on screen cannot differ.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportPalette {
    #[default]
    Green,
    Blue,
    Graphite,
    Warm,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportPaletteColors {
    id: ReportPalette,
    /// The band, the key figures and the longest bar.
    high: &'static str,
    /// The shortest bar: bars go from light to dark with their value.
    low: &'static str,
    /// Lines and columns over time.
    main: &'static str,
    /// Behind the cards.
    desk: &'static str,
    edge: &'static str,
    /// Parts of a ring, in an order whose neighbours a colour-blind reader
    /// tells apart (CVD difference of 8 or more between adjacent ones).
    series: [&'static str; 6],
}

static PALETTES: [ReportPaletteColors; 4] = [
    ReportPaletteColors {
        id: ReportPalette::Green,
        high: "#0b6b5d",
        low: "#7fc0b3",
        main: "#008672",
        desk: "#eef3f1",
        edge: "#dbe5e1",
        series: [
            "#008672", "#d97b16", "#3b74c9", "#c0508f", "#6f9a1f", "#6a4fb5",
        ],
    },
    ReportPaletteColors {
        id: ReportPalette::Blue,
        high: "#1f4e8c",
        low: "#9dbce4",
        main: "#3b74c9",
        desk: "#eef2f8",
        edge: "#d9e2ee",
        series: [
            "#3b74c9", "#d97b16", "#c0508f", "#6f9a1f", "#6a4fb5", "#008672",
        ],
    },
    ReportPaletteColors {
        id: ReportPalette::Graphite,
        high: "#37474f",
        low: "#aab7bd",
        main: "#546e7a",
        desk: "#f0f2f3",
        edge: "#dde2e4",
        series: [
            "#3b74c9", "#d97b16", "#c0508f", "#6f9a1f", "#6a4fb5", "#008672",
        ],
    },
    ReportPaletteColors {
        id: ReportPalette::Warm,
        high: "#9a3f1d",
        low: "#eeb08f",
        main: "#c2571f",
        desk: "#f8f2ec",
        edge: "#eaded2",
        series: [
            "#c2571f", "#3b74c9", "#008672", "#6a4fb5", "#6f9a1f", "#c0508f",
        ],
    },
];

impl ReportPalette {
    fn colors(self) -> &'static ReportPaletteColors {
        PALETTES
            .iter()
            .find(|palette| palette.id == self)
            .unwrap_or(&PALETTES[0])
    }
}

const CARD_COLOR: &str = "#ffffff";
const INK: &str = "#17272a";
const INK_SOFT: &str = "#52646a";
const GRID: &str = "#e1e8e6";
/// Measures the summary shows beside the main one.
const MAX_OTHER_METRICS: usize = 3;
const MAX_CARDS: usize = 5;
/// Above this width a ring would float in an empty card: bars fill it.
const MAX_SHARE_WIDTH: u32 = 640;
/// Longest line that fits beside the name of the page.
const MAX_HEADER_DETAIL: usize = 110;
/// Letters of the person's own title that leave room for the line beside it.
const MAX_TITLE: usize = 40;
/// Longest of the names Columnia gives a page («Comparación»).
const USUAL_TITLE: usize = 11;
/// Bars the preview draws; Power BI shows the rest by scrolling.
const PREVIEW_BARS: usize = 8;
/// The ones that fit in a card lower than this.
const PREVIEW_BARS_LOW: usize = 5;
const LOW_CARD: u32 = 280;
const PREVIEW_ROWS: usize = 14;
const PREVIEW_SLICER_VALUES: usize = 6;
/// Filter as a drop-down list: its name and one line.
const SLICER_HEIGHT: u32 = 92;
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

    /// Charts of categories the page holds.
    fn max_categories(self) -> usize {
        match self {
            Self::Summary => 4,
            _ => 2,
        }
    }

    /// The same in one word, for the band of the page.
    fn heading(self) -> &'static str {
        match self {
            Self::Summary => "Resumen",
            Self::Evolution => "Evolución",
            Self::Categories => "Comparación",
            Self::Detail => "Detalle",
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

impl ReportMetric {
    fn column(&self) -> Option<&String> {
        match self {
            Self::Rows => None,
            Self::Sum { column } | Self::Average { column } => Some(column),
        }
    }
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

/// The person's title in one line, or `None` to use the name of the page.
fn clean_title(title: Option<&str>) -> Option<String> {
    let words = title?
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let short = words.chars().take(MAX_TITLE).collect::<String>();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_owned())
}

/// A complete design: what the preview drew and what the project will hold.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportDesign {
    template: ReportTemplate,
    metric: ReportMetric,
    date: Option<String>,
    categories: Vec<String>,
    /// The rest of the measures, which only the summary shows.
    #[serde(default)]
    other_metrics: Vec<ReportMetric>,
    table_columns: Vec<String>,
    /// The name the person gave the report; without it, the one of the page.
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    palette: ReportPalette,
}

impl ReportDesign {
    fn heading(&self) -> String {
        clean_title(self.title.as_deref()).unwrap_or_else(|| self.template.heading().to_owned())
    }

    /// The columns it uses; the date only counts if it is drawn.
    fn shown_columns(&self, with_date: bool, with_table: bool) -> Vec<&String> {
        let table = self.table_columns.iter().filter(|_| with_table);
        std::iter::once(&self.metric)
            .chain(&self.other_metrics)
            .filter_map(ReportMetric::column)
            .chain(self.date.iter().filter(|_| with_date))
            .chain(&self.categories)
            .chain(table)
            .collect()
    }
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
    /// Columns the summary has no place for, so nobody takes it for everything.
    left_out: Vec<String>,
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
    palettes: Vec<ReportPaletteColors>,
}

/// What of the design a visual shows, so it can be changed on the visual itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum ReportEdit {
    Title,
    Category,
    Date,
    Metric,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportVisual {
    id: String,
    /// Short name of what is shown: «Total por ciudad».
    title: String,
    /// How it is calculated: «Suma, de mayor a menor».
    subtitle: Option<String>,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    /// The category it compares or filters by.
    column: Option<String>,
    edits: Vec<ReportEdit>,
    content: VisualContent,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum VisualContent {
    Header,
    Card {
        value: Option<f64>,
        format: FigureFormat,
        /// «dic 2025: +12 % vs nov», when two whole periods can be compared.
        change: Option<String>,
    },
    Bars {
        items: Vec<ReportPoint>,
        more_count: usize,
        /// Smallest value of every bar, also of the ones left out: it is the
        /// light end of the colour scale.
        lowest: f64,
        format: FigureFormat,
    },
    Share {
        items: Vec<ReportPoint>,
    },
    Columns {
        items: Vec<ReportPoint>,
        format: FigureFormat,
    },
    Line {
        items: Vec<ReportPoint>,
        format: FigureFormat,
    },
    Slicer {
        values: Vec<Option<String>>,
        more_count: usize,
    },
    Table {
        columns: Vec<String>,
        /// Whether each column holds numbers, which read aligned to the right.
        numeric: Vec<bool>,
        rows: Vec<Vec<Option<String>>>,
    },
}

/// How a chart writes its figures: in units, thousands or millions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct FigureFormat {
    unit: u32,
    decimals: u8,
}

impl FigureFormat {
    /// Every digit counts up to ten thousand; from there decimals are noise.
    fn full(values: impl Iterator<Item = f64> + Clone) -> Self {
        let largest = values
            .clone()
            .fold(0.0_f64, |top, value| top.max(value.abs()));
        let whole = values.into_iter().all(|value| value.fract() == 0.0);
        Self {
            unit: 1,
            decimals: if whole || largest >= 10_000.0 { 0 } else { 2 },
        }
    }

    /// For axes and narrow columns: «591 mil».
    fn compact(values: impl Iterator<Item = f64> + Clone) -> Self {
        let largest = values
            .clone()
            .fold(0.0_f64, |top, value| top.max(value.abs()));
        match largest {
            10_000_000.0.. => Self {
                unit: 1_000_000,
                decimals: 0,
            },
            1_000_000.0.. => Self {
                unit: 1_000_000,
                decimals: 1,
            },
            10_000.0.. => Self {
                unit: 1_000,
                decimals: 0,
            },
            _ => Self::full(values),
        }
    }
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
    /// Name of the measure in the Power BI model, with no doubt about what it does.
    fn model_name(&self) -> String {
        match self {
            Self::Rows => "Filas".to_owned(),
            Self::Distinct(column) => format!("Valores distintos de {column}"),
            Self::Sum(column) => format!("Suma de {column}"),
            Self::Average(column) => format!("Promedio de {column}"),
        }
    }

    /// The name a reader needs: the column itself. The subtitle says the rest.
    fn title(&self) -> String {
        match self {
            Self::Rows => "Filas".to_owned(),
            Self::Distinct(column) => format!("{} (distintos)", sentence_case(column)),
            Self::Sum(column) => sentence_case(column),
            Self::Average(column) => format!("{} promedio", sentence_case(column)),
        }
    }

    /// The name on a figure with no second line: «Total de ventas».
    fn card_title(&self) -> String {
        match self {
            Self::Sum(column) if !words(column).to_lowercase().contains("total") => {
                format!("Total de {}", in_sentence(column))
            }
            _ => self.title(),
        }
    }

    fn calculation(&self) -> &'static str {
        match self {
            Self::Rows => "Número de filas",
            Self::Distinct(_) => "Valores distintos",
            Self::Sum(_) => "Suma",
            Self::Average(_) => "Promedio",
        }
    }
}

fn sentence_case(column: &str) -> String {
    let text = words(column);
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A column inside a title: «Ciudad» loses its capital, «IVA» keeps its own.
fn in_sentence(column: &str) -> String {
    let text = words(column);
    let mut letters = text.chars();
    match letters.next() {
        Some(first) if !letters.clone().any(char::is_uppercase) => {
            first.to_lowercase().chain(letters).collect()
        }
        _ => text,
    }
}

/// «mes, ciudad y canal».
fn spoken_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} y {last}", rest.join(", ")),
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

/// The last whole period of a date and the one before. A month still running
/// would always look like a fall, so it is never compared.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    date: String,
    previous: NaiveDate,
    start: NaiveDate,
    /// First day after the period.
    end: NaiveDate,
    yearly: bool,
}

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
];

impl Change {
    /// The words around the percentage: «dic 2025: » and « vs nov».
    fn words(&self) -> (String, String) {
        let month = |date: NaiveDate| MONTHS[date.month0() as usize];
        if self.yearly {
            (
                format!("{}: ", self.start.year()),
                format!(" vs {}", self.previous.year()),
            )
        } else {
            (
                format!("{} {}: ", month(self.start), self.start.year()),
                format!(" vs {}", month(self.previous)),
            )
        }
    }

    /// The comparison as the card writes it. `None` when a percentage would say
    /// nothing: no figure, a base that is not positive or a jump of ten times.
    fn text(&self, plan: &LazyFrame, measure: &Measure) -> Result<Option<String>, String> {
        let between = |from: NaiveDate, to: NaiveDate| {
            let day = days(&self.date);
            let rows = plan.clone().filter(
                day.clone()
                    .gt_eq(lit(day_number(from)))
                    .and(day.lt(lit(day_number(to)))),
            );
            card_value(&rows, measure)
        };
        let current = between(self.start, self.end)?;
        let base = between(self.previous, self.start)?;
        let (Some(current), Some(base)) = (current, base) else {
            return Ok(None);
        };
        // Power BI counts no rows as a blank.
        if base <= 0.0 || (*measure == Measure::Rows && current == 0.0) {
            return Ok(None);
        }
        let percent = ((current / base - 1.0) * 100.0).round();
        if percent.abs() >= 1_000.0 {
            return Ok(None);
        }
        let (before, after) = self.words();
        let percent = match percent as i64 {
            0 => "0".to_owned(),
            percent => format!("{percent:+}"),
        };
        Ok(Some(format!("{before}{percent} %{after}")))
    }

    /// The same text as a DAX measure, so it follows the filters of the page.
    fn dax(&self, measure: &str, date: &str) -> String {
        let measure = format!("[{}]", measure.replace(']', "]]"));
        let day =
            |date: NaiveDate| format!("DATE({}, {}, {})", date.year(), date.month(), date.day());
        let between = |from: NaiveDate, to: NaiveDate| {
            format!(
                "CALCULATE({measure}, {date} >= {} && {date} < {})",
                day(from),
                day(to)
            )
        };
        let (before, after) = self.words();
        format!(
            "VAR Actual = {} VAR Base = {} VAR Cambio = ROUND(DIVIDE(Actual, Base) - 1, 2) RETURN IF(NOT ISBLANK(Actual) && Base > 0 && ABS(Cambio) < 10, \"{before}\" & FORMAT(Cambio, \"+0 %;-0 %;0 %\") & \"{after}\")",
            between(self.start, self.end),
            between(self.previous, self.start),
        )
    }
}

fn day_number(date: NaiveDate) -> i32 {
    date.signed_duration_since(NaiveDate::default()).num_days() as i32
}

/// The last two whole periods with dates, if the data reach that far back.
fn last_change(plan: &LazyFrame, date: &str, period: Period) -> Result<Option<Change>, String> {
    let frame = collect(plan.clone().select([days(date).unique().alias("day")]))?;
    let dates = frame
        .column("day")
        .and_then(|column| column.i32().cloned())
        .map_err(|error| format!("No se pudo leer la columna '{date}': {error}"))?
        .iter()
        .flatten()
        .filter_map(date_of)
        .collect::<Vec<_>>();
    let (Some(first), Some(last)) = (dates.iter().min(), dates.iter().max()) else {
        return Ok(None);
    };
    let yearly = period == Period::Year;
    let step = chrono::Months::new(if yearly { 12 } else { 1 });
    let start_of = |date: NaiveDate| {
        let month = if yearly { 1 } else { date.month() };
        NaiveDate::from_ymd_opt(date.year(), month, 1)
    };
    // A figure a month, dated on the first day, stands for the whole month.
    let covered = if dates.iter().all(|date| date.day() == 1) {
        let yearly = dates.iter().all(|date| date.month() == 1);
        last.checked_add_months(chrono::Months::new(if yearly { 12 } else { 1 }))
    } else {
        last.succ_opt()
    };
    let change = || {
        let mut start = start_of(*last)?;
        let mut end = start.checked_add_months(step)?;
        if covered? < end {
            end = start;
            start = start.checked_sub_months(step)?;
        }
        let previous = start.checked_sub_months(step)?;
        (*first <= previous).then(|| Change {
            date: date.to_owned(),
            previous,
            start,
            end,
            yearly,
        })
    };
    Ok(change())
}

#[derive(Clone, Debug, PartialEq)]
enum PlannedContent {
    /// The name of the page and what it covers.
    Header {
        title: String,
        detail: String,
    },
    Card {
        measure: Measure,
        change: Option<Change>,
    },
    Bars {
        column: String,
        measure: Measure,
    },
    /// Parts of a whole, as a ring.
    Share {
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
    /// The title says it all: no second line, which leaves room for the data.
    single_title: bool,
    content: PlannedContent,
}

impl PlannedVisual {
    fn title(&self) -> String {
        match &self.content {
            PlannedContent::Header { title, .. } => title.clone(),
            PlannedContent::Card { measure, .. } if self.single_title => measure.card_title(),
            PlannedContent::Card { measure, .. } => measure.title(),
            PlannedContent::Bars { column, measure }
            | PlannedContent::Share { column, measure } => {
                format!("{} por {}", measure.title(), in_sentence(column))
            }
            PlannedContent::Columns {
                period, measure, ..
            }
            | PlannedContent::Line {
                period, measure, ..
            } => {
                format!("{} por {}", measure.title(), period.label())
            }
            PlannedContent::Slicer(column) => sentence_case(column),
            PlannedContent::Table(_) => "Filas".to_owned(),
        }
    }

    fn subtitle(&self) -> Option<String> {
        if self.single_title {
            return None;
        }
        Some(match &self.content {
            PlannedContent::Header { detail, .. } => detail.clone(),
            PlannedContent::Card { measure, .. } => measure.calculation().to_owned(),
            PlannedContent::Bars { measure, .. } => {
                format!("{}, de mayor a menor", measure.calculation())
            }
            PlannedContent::Columns {
                period, measure, ..
            }
            | PlannedContent::Line {
                period, measure, ..
            } => format!("{} de cada {}", measure.calculation(), period.label()),
            PlannedContent::Table(_) => "En el orden del archivo".to_owned(),
            PlannedContent::Slicer(_) | PlannedContent::Share { .. } => return None,
        })
    }

    fn column(&self) -> Option<&String> {
        match &self.content {
            PlannedContent::Bars { column, .. }
            | PlannedContent::Share { column, .. }
            | PlannedContent::Slicer(column) => Some(column),
            _ => None,
        }
    }

    /// What can be changed on it. A figure of another measure is Columnia's own.
    fn edits(&self, metric: &ReportMetric) -> Vec<ReportEdit> {
        let (place, measure) = match &self.content {
            PlannedContent::Header { .. } => return vec![ReportEdit::Title],
            PlannedContent::Table(_) => return Vec::new(),
            PlannedContent::Slicer(_) => return vec![ReportEdit::Category],
            PlannedContent::Card { measure, .. } => (None, measure),
            PlannedContent::Bars { measure, .. } | PlannedContent::Share { measure, .. } => {
                (Some(ReportEdit::Category), measure)
            }
            PlannedContent::Columns { measure, .. } | PlannedContent::Line { measure, .. } => {
                (Some(ReportEdit::Date), measure)
            }
        };
        // The total and the average of the main measure are both its own.
        let main = match measure {
            Measure::Rows => *metric == ReportMetric::Rows,
            Measure::Sum(column) | Measure::Average(column) => metric.column() == Some(column),
            Measure::Distinct(_) => false,
        };
        place
            .into_iter()
            .chain(main.then_some(ReportEdit::Metric))
            .collect()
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
            y: BODY_TOP + y,
            width,
            height,
            single_title: design.template == ReportTemplate::Summary,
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
    let covered = {
        let by_date = matches!(
            design.template,
            ReportTemplate::Summary | ReportTemplate::Evolution
        );
        let mut by = Vec::new();
        by.extend(
            period
                .as_ref()
                .filter(|_| by_date)
                .map(|(_, period)| period.label().to_owned()),
        );
        let shown = match design.template {
            ReportTemplate::Evolution => 1,
            template => template.max_categories(),
        };
        by.extend(
            design
                .categories
                .iter()
                .take(shown)
                .map(|column| in_sentence(column)),
        );
        by
    };
    match design.template {
        ReportTemplate::Summary => {
            let change = match &period {
                Some((date, period)) => last_change(plan, date, *period)?,
                None => None,
            };
            // The comparison takes a line of its own.
            let card_height = if change.is_some() { 108 } else { 96 };
            let cards = summary_cards(design);
            for (x, width, measure) in shared_row(vec![1; cards.len()], cards) {
                let change = change
                    .clone()
                    .filter(|_| !matches!(measure, Measure::Distinct(_)));
                let card = PlannedContent::Card { measure, change };
                place(x, 0, width, card_height, card);
            }
            let rows = summary_charts(design, line, period.as_ref());
            let top = card_height + GAP;
            let count = rows.len() as u32;
            let mut ring = false;
            for (index, (weights, charts)) in rows.into_iter().enumerate() {
                let height = (BODY_HEIGHT - top - GAP * (count - 1)) / count;
                let y = top + index as u32 * (height + GAP);
                for (x, width, mut chart) in shared_row(weights, charts) {
                    // One ring a page, where the parts of a whole are few.
                    if let PlannedContent::Bars { column, measure } = &chart {
                        if !ring && width <= MAX_SHARE_WIDTH && is_share(plan, column, measure)? {
                            ring = true;
                            chart = PlannedContent::Share {
                                column: column.clone(),
                                measure: measure.clone(),
                            };
                        }
                    }
                    place(x, y, width, height, chart);
                }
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
            let top_height = if below.is_empty() { BODY_HEIGHT } else { 336 };
            place(0, 0, INNER_WIDTH, top_height, line);
            let width = if below.len() == 2 { half } else { INNER_WIDTH };
            for (index, chart) in below.into_iter().enumerate() {
                let top = top_height + GAP;
                place(
                    index as u32 * (width + GAP),
                    top,
                    width,
                    BODY_HEIGHT - top,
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
            let height = (BODY_HEIGHT - GAP * (count - 1)) / count;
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
                    SLICER_HEIGHT,
                    PlannedContent::Slicer(column.clone()),
                );
            }
            let top = if count == 0 { 0 } else { SLICER_HEIGHT + GAP };
            let table = PlannedContent::Table(design.table_columns.clone());
            place(0, top, INNER_WIDTH, BODY_HEIGHT - top, table);
        }
    }
    let heading = design.heading();
    // The title is written half again as large as the line beside it.
    let most = MAX_HEADER_DETAIL - heading.chars().count().saturating_sub(USUAL_TITLE) * 3 / 2;
    let detail = match design.template {
        ReportTemplate::Detail => "Todas las filas, con sus filtros".to_owned(),
        _ => {
            // A cut that does not fit is left out whole, never half a word.
            let mut shown = covered.clone();
            loop {
                let mut names = shown.clone();
                if names.len() < covered.len() {
                    names.push("más".to_owned());
                }
                let text = format!("{} por {}", measure.title(), spoken_list(&names));
                if shown.len() <= 1 || text.chars().count() <= most {
                    break text;
                }
                shown.pop();
            }
        }
    };
    visuals.insert(
        0,
        PlannedVisual {
            x: 0,
            y: 0,
            width: PAGE_WIDTH,
            height: HEADER_HEIGHT,
            single_title: false,
            content: PlannedContent::Header {
                title: heading,
                detail,
            },
        },
    );
    Ok(Ok(visuals))
}

/// The boxes of a row: each takes its share of the width, on the same columns.
fn shared_row<T>(weights: Vec<u32>, contents: Vec<T>) -> Vec<(u32, u32, T)> {
    let total = weights.iter().sum::<u32>().max(1);
    let unit = (INNER_WIDTH - GAP * (total - 1)) / total;
    let mut x = 0;
    weights
        .into_iter()
        .zip(contents)
        .map(|(weight, content)| {
            let width = weight * unit + (weight - 1) * GAP;
            let left = x;
            x += width + GAP;
            // The last box takes the pixels the division leaves over.
            let width = if INNER_WIDTH - left - width < GAP {
                INNER_WIDTH - left
            } else {
                width
            };
            (left, width, content)
        })
        .collect()
}

/// The key figures: rows, the main measure and every other one. The second
/// reading of the main measure, or the distinct values, only fill what is left.
fn summary_cards(design: &ReportDesign) -> Vec<Measure> {
    let others = design.other_metrics.iter().map(Measure::from);
    let room = MAX_CARDS.saturating_sub(1 + others.len());
    let mut cards = vec![Measure::Rows];
    match &design.metric {
        ReportMetric::Rows => {
            let distinct = design.categories.iter().take(room.min(2)).cloned();
            cards.extend(distinct.map(Measure::Distinct));
        }
        ReportMetric::Sum { column } | ReportMetric::Average { column } if room >= 2 => {
            cards.push(Measure::Sum(column.clone()));
            cards.push(Measure::Average(column.clone()));
        }
        metric => cards.push(Measure::from(metric)),
    }
    cards.extend(others);
    cards
}

/// The charts of the summary by rows, with the share of the width of each one.
///
/// First the main measure over time and by every category; the other measures
/// take the places left, so a dataset with few columns still fills the page.
fn summary_charts(
    design: &ReportDesign,
    line: Option<PlannedContent>,
    period: Option<&(String, Period)>,
) -> Vec<(Vec<u32>, Vec<PlannedContent>)> {
    let by = |measure: &Measure| {
        let measure = measure.clone();
        design
            .categories
            .iter()
            .map(move |column| PlannedContent::Bars {
                column: column.clone(),
                measure: measure.clone(),
            })
    };
    let others = design.other_metrics.iter().map(Measure::from);
    let others = others.collect::<Vec<_>>();
    let mut charts = by(&Measure::from(&design.metric)).collect::<Vec<_>>();
    if let Some((date, period)) = period {
        charts.extend(others.iter().map(|measure| PlannedContent::Line {
            date: date.clone(),
            period: *period,
            measure: measure.clone(),
        }));
    }
    charts.extend(others.iter().flat_map(by));
    let dated = line.is_some();
    // Two rows of three places; the main line takes two of them.
    charts.truncate(if dated { 4 } else { 6 });
    let rows: &[&[u32]] = match (dated, charts.len()) {
        (true, 0) => &[&[1]],
        (true, 1) => &[&[2, 1]],
        (true, 2) => &[&[1], &[1, 1]],
        (true, 3) => &[&[2, 1], &[1, 1]],
        (true, _) => &[&[2, 1], &[1, 1, 1]],
        // Without dates or categories the rows themselves are the summary.
        (false, 0) if design.table_columns.is_empty() => &[],
        (false, 0) => {
            charts.push(PlannedContent::Table(design.table_columns.clone()));
            &[&[1]]
        }
        (false, 1) => &[&[1]],
        (false, 2) => &[&[1, 1]],
        (false, 3) => &[&[1, 1, 1]],
        (false, 4) => &[&[1, 1], &[1, 1]],
        (false, 5) => &[&[1, 1, 1], &[1, 1]],
        (false, _) => &[&[1, 1, 1], &[1, 1, 1]],
    };
    let mut charts = line.into_iter().chain(charts);
    rows.iter()
        .map(|weights| {
            let row = charts.by_ref().take(weights.len()).collect();
            (weights.to_vec(), row)
        })
        .collect()
}

/// Whether the values of a column are few parts of one whole. An average is not
/// a whole, and a negative part has no place in a ring.
fn is_share(plan: &LazyFrame, column: &str, measure: &Measure) -> Result<bool, String> {
    if matches!(measure, Measure::Average(_) | Measure::Distinct(_)) {
        return Ok(false);
    }
    let items = by_category(plan, column, measure)?;
    Ok(SHARE_PARTS.contains(&items.len()) && items.iter().all(|point| point.value > 0.0))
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

fn preview_content(plan: &LazyFrame, visual: &PlannedVisual) -> Result<VisualContent, String> {
    Ok(match &visual.content {
        PlannedContent::Header { .. } => VisualContent::Header,
        PlannedContent::Card { measure, change } => {
            let value = card_value(plan, measure)?;
            // Whole, to the last digit: a key figure is never shortened.
            VisualContent::Card {
                value,
                format: FigureFormat::full(value.into_iter()),
                change: match change {
                    Some(change) => change.text(plan, measure)?,
                    None => None,
                },
            }
        }
        PlannedContent::Bars { column, measure } => {
            let mut items = by_category(plan, column, measure)?;
            let fits = if visual.height < LOW_CARD {
                PREVIEW_BARS_LOW
            } else {
                PREVIEW_BARS
            };
            let more_count = items.len().saturating_sub(fits);
            let lowest = items.last().map_or(0.0, |point| point.value);
            let format = FigureFormat::full(items.iter().map(|point| point.value));
            items.truncate(fits);
            VisualContent::Bars {
                items,
                more_count,
                lowest,
                format,
            }
        }
        PlannedContent::Share { column, measure } => VisualContent::Share {
            items: by_category(plan, column, measure)?,
        },
        PlannedContent::Columns {
            date,
            period,
            measure,
        } => {
            let items = by_period(plan, date, *period, measure)?;
            VisualContent::Columns {
                format: FigureFormat::compact(items.iter().map(|point| point.value)),
                items,
            }
        }
        PlannedContent::Line {
            date,
            period,
            measure,
        } => {
            // A date axis has no place for rows without a date.
            let items = by_period(plan, date, *period, measure)?
                .into_iter()
                .filter(|point| point.label.is_some())
                .collect::<Vec<_>>();
            VisualContent::Line {
                format: FigureFormat::compact(items.iter().map(|point| point.value)),
                items,
            }
        }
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
            numeric: {
                let schema = plan
                    .clone()
                    .collect_schema()
                    .map_err(|error| format!("No se pudo leer la tabla del informe: {error}"))?;
                columns
                    .iter()
                    .map(|column| {
                        schema
                            .get(column.as_str())
                            .is_some_and(DataType::is_primitive_numeric)
                    })
                    .collect()
            },
            columns: columns.clone(),
            rows: table_rows(plan, columns)?,
        },
    })
}

/// How a number is read, by the words of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NumberKind {
    /// Money: what a summary is usually about.
    Amount,
    /// Units: also added up.
    Count,
    /// An age, a price or a score is averaged.
    Level,
    /// A year, a reference or a place: no arithmetic says anything.
    Label,
}

fn number_kind(column: &str) -> NumberKind {
    let names = split(column);
    let is = |list: &[&str]| names.iter().any(|name| list.contains(&name.as_str()));
    // By its beginning, so «ventas» and «totalventas» count, but not «inventario».
    let starts = |list: &[&str]| {
        names
            .iter()
            .any(|name| list.iter().any(|word| name.starts_with(word)))
    };
    if is(&[
        "año",
        "anio",
        "ano",
        "year",
        "mes",
        "month",
        "dia",
        "día",
        "day",
        "semana",
        "week",
        "trimestre",
        "quarter",
        "id",
        "folio",
        "codigo",
        "código",
        "code",
        "zip",
        "cp",
        "postal",
        "lat",
        "lon",
        "lng",
        "latitud",
        "longitud",
        "latitude",
        "longitude",
    ]) {
        return NumberKind::Label;
    }
    let total = starts(&["total"]);
    let relative = is(&[
        "precio",
        "price",
        "unitario",
        "unit",
        "medio",
        "media",
        "promedio",
        "average",
        "avg",
        "tasa",
        "rate",
        "porcentaje",
        "percent",
        "percentage",
        "pct",
        "margen",
        "margin",
    ]);
    if relative && !total {
        NumberKind::Level
    } else if starts(&["cantidad", "unidades", "quantity", "units"]) {
        NumberKind::Count
    } else if total
        || starts(&[
            "importe",
            "monto",
            "venta",
            "ingreso",
            "gasto",
            "coste",
            "costo",
            "factura",
            "amount",
            "sale",
            "revenue",
            "profit",
            "beneficio",
        ])
    {
        NumberKind::Amount
    } else {
        NumberKind::Level
    }
}

fn natural_metric(column: &str) -> ReportMetric {
    let column = column.to_owned();
    if number_kind(&column) < NumberKind::Level {
        ReportMetric::Sum { column }
    } else {
        ReportMetric::Average { column }
    }
}

/// The preview of a request over the prepared data, with every choice resolved.
pub(super) fn report_preview(
    plan: LazyFrame,
    profile: &DatasetProfile,
    request: ReportRequest,
) -> Result<ReportPreview, String> {
    let most = request.template.max_categories();
    let summary = request.template == ReportTemplate::Summary;
    let offered = explore::report_columns(&plan, profile, most + MAX_OTHER_METRICS)?;
    let check = |options: &[String], column: &String| {
        if options.contains(column) {
            Ok(())
        } else {
            Err(format!(
                "La columna '{column}' no se puede usar en este gráfico."
            ))
        }
    };
    // «Unidades», from 1 to 9, is added up: it is no category.
    let counted = |column: &String| {
        offered.numeric_categories.contains(column) && number_kind(column) < NumberKind::Level
    };
    let mut measures = offered.automatic_measures.clone();
    measures.extend(
        offered
            .numeric_categories
            .iter()
            .filter(|column| counted(column))
            .cloned(),
    );
    measures.retain(|column| number_kind(column) != NumberKind::Label);
    // What most people look for goes first: money, then units, then the rest.
    measures.sort_by_key(|column| number_kind(column));
    let metric = match request.metric {
        Some(metric) => {
            if let ReportMetric::Sum { column } | ReportMetric::Average { column } = &metric {
                check(&offered.measures, column)?;
            }
            metric
        }
        None => measures
            .first()
            .map_or(ReportMetric::Rows, |column| natural_metric(column)),
    };
    if let Some(date) = request.date.as_ref() {
        check(&offered.dates, date)?;
    }
    let categories = match request.categories {
        Some(chosen) => {
            for column in &chosen {
                check(&offered.categories, column)?;
            }
            let mut unique = Vec::new();
            for column in chosen {
                if !unique.contains(&column) {
                    unique.push(column);
                }
            }
            // The summary compares more columns than the other pages: coming
            // from it, they keep the first ones.
            unique.truncate(most);
            unique
        }
        None => {
            let mut proposed = offered.automatic_categories;
            proposed.retain(|column| {
                let named = split(column);
                // The line already tells the months; «valoración» by itself tells nothing.
                let is_period = offered.automatic_date.is_some()
                    && matches!(
                        named.as_slice(),
                        [only] if ["mes", "month", "año", "anio", "year"].contains(&only.as_str())
                    );
                !counted(column) && !is_period && Some(column) != metric.column()
            });
            proposed.truncate(most);
            proposed
        }
    };
    let other_metrics = if summary {
        let measured = metric.column();
        measures
            .iter()
            .filter(|column| Some(*column) != measured && !categories.contains(column))
            .take(MAX_OTHER_METRICS)
            .map(|column| natural_metric(column))
            .collect()
    } else {
        Vec::new()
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
        other_metrics,
        table_columns,
        // Neither changes a figure: the dialog puts them on the page by itself.
        title: None,
        palette: ReportPalette::default(),
    };
    let (planned, unavailable) = match plan_visuals(&plan, &design)? {
        Ok(planned) => (planned, None),
        Err(reason) => (Vec::new(), Some(reason)),
    };
    let left_out = if summary && unavailable.is_none() {
        let shows_table = planned
            .iter()
            .any(|visual| matches!(visual.content, PlannedContent::Table(_)));
        let shows_date = planned
            .iter()
            .any(|visual| matches!(visual.content, PlannedContent::Line { .. }));
        let shown = design.shown_columns(shows_date, shows_table);
        profile
            .columns
            .iter()
            .filter(|column| column.name != "_cambios" && !shown.contains(&&column.name))
            .map(|column| column.name.clone())
            .collect()
    } else {
        Vec::new()
    };
    let visuals = planned
        .into_iter()
        .enumerate()
        .map(|(index, visual)| {
            Ok(ReportVisual {
                id: visual_id(index),
                title: visual.title(),
                subtitle: visual.subtitle(),
                x: visual.x,
                y: visual.y,
                width: visual.width,
                height: visual.height,
                column: visual.column().cloned(),
                edits: visual.edits(&design.metric),
                content: preview_content(&plan, &visual)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(ReportPreview {
        left_out,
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
            palettes: PALETTES.to_vec(),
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
    /// The comparison under a key figure: its measure, its periods and its name.
    changes: Vec<(Measure, Change, String)>,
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
            changes: Vec::new(),
            periods: Vec::new(),
            row_number: None,
        };
        for visual in visuals {
            match &visual.content {
                PlannedContent::Card { measure, change } => {
                    model.add_measure(&mut names, measure);
                    if let Some(change) = change {
                        let name = names.claim(&format!("Cambio de {}", measure.model_name()));
                        model.changes.push((measure.clone(), change.clone(), name));
                    }
                }
                PlannedContent::Bars { measure, .. } | PlannedContent::Share { measure, .. } => {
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
                PlannedContent::Slicer(_) | PlannedContent::Header { .. } => {}
            }
        }
        model
    }

    fn add_measure(&mut self, names: &mut ModelNames, measure: &Measure) {
        if !self.measures.iter().any(|(known, _)| known == measure) {
            self.measures
                .push((measure.clone(), names.claim(&measure.model_name())));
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

    fn change_name(&self, measure: &Measure) -> Option<&str> {
        self.changes
            .iter()
            .find(|(known, _, _)| known == measure)
            .map(|(_, _, name)| name.as_str())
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
        for (measure, change, name) in &self.changes {
            let column = self.column(&change.date)?;
            if column.tmdl_type != "dateTime" {
                return Err(format!(
                    "La columna '{}' no es una fecha en la copia exportada.",
                    change.date
                ));
            }
            let _ = write!(
                text,
                "\tmeasure {} = {}\n\n",
                tmdl_name(name),
                change.dax(self.measure_name(measure), &dax_column(&column.name))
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

fn solid(color: &str) -> serde_json::Value {
    serde_json::json!({ "solid": { "color": text_literal(color) } })
}

fn text_literal(value: &str) -> serde_json::Value {
    literal(&format!("'{}'", value.replace('\'', "''")))
}

const THEME_FILE: &str = "Columnia.json";
const FABRIC_SCHEMAS: &str = "https://developer.microsoft.com/json-schemas/fabric/";

fn report_schema(name: &str) -> String {
    format!("{FABRIC_SCHEMAS}item/report/definition/{name}/schema.json")
}

/// The card every visual sits on: its name, how it is calculated and its edges.
fn container(
    visual: &PlannedVisual,
    model: &Model,
    colors: &ReportPaletteColors,
) -> serde_json::Value {
    use serde_json::json;
    let shown = |value: bool| literal(if value { "true" } else { "false" });
    if matches!(visual.content, PlannedContent::Header { .. }) {
        return json!({
            "title": [{ "properties": { "show": shown(false) } }],
            "background": [{ "properties": { "show": shown(true), "color": solid(colors.high), "transparency": literal("0D") } }],
            "border": [{ "properties": { "show": shown(false) } }],
            "padding": [{ "properties": { "left": literal("20D"), "top": literal("10D") } }],
        });
    }
    let low_card = visual.single_title && matches!(visual.content, PlannedContent::Card { .. });
    let mut container = json!({
        "title": [{ "properties": {
            "show": shown(true),
            "text": text_literal(&visual.title()),
            // A second line would push the figure out of a low card.
            "titleWrap": shown(false),
            "fontColor": solid(INK),
            "fontSize": literal(if low_card { "12D" } else { "13D" }),
            "bold": shown(true),
        } }],
        "background": [{ "properties": { "show": shown(true), "color": solid(CARD_COLOR), "transparency": literal("0D") } }],
        "border": [{ "properties": { "show": shown(true), "color": solid(colors.edge), "radius": literal("12D") } }],
        "padding": [{ "properties": {
            "top": literal("10D"), "bottom": literal("10D"), "left": literal("14D"), "right": literal("14D"),
        } }],
    });
    if let Some(subtitle) = visual.subtitle() {
        container["subTitle"] = json!([{ "properties": {
            "show": shown(true),
            "text": text_literal(&subtitle),
            "fontColor": solid(INK_SOFT),
            "fontSize": literal("10D"),
        } }]);
    }
    if let PlannedContent::Card { measure, .. } = &visual.content {
        if let Some(name) = model.change_name(measure) {
            // The second line is a measure: it changes with the filters.
            container["subTitle"] = json!([{ "properties": {
                "show": shown(true),
                "text": { "expr": { "Measure": {
                    "Expression": { "SourceRef": { "Entity": TABLE } }, "Property": name,
                } } },
                "titleWrap": shown(false),
                "fontColor": solid(INK_SOFT),
                "fontSize": literal("10D"),
            } }]);
        }
    }
    container
}

/// Figures written the way the preview does.
fn figure_properties(format: FigureFormat) -> serde_json::Value {
    serde_json::json!({
        "labelDisplayUnits": literal(&format!("{}D", format.unit)),
        "labelPrecision": literal(&format!("{}L", format.decimals)),
    })
}

/// Points of a key figure: a long one gets smaller so that all of it fits.
fn card_font_size(value: Option<f64>, format: FigureFormat, compared: bool) -> usize {
    let digits = value.map_or(0, |value| {
        format!("{:.*}", usize::from(format.decimals), value.abs()).len()
    });
    // One separator every three digits, and the sign.
    let length = digits + digits.saturating_sub(1) / 3 + 1;
    (330 / length.max(1)).clamp(12, if compared { 24 } else { 30 })
}

/// One visual of the page as a PBIR `visual.json`. `shown` is what the preview
/// draws for it: the figures decide units and the edge of the axis.
fn visual_document(
    index: usize,
    visual: &PlannedVisual,
    shown: &VisualContent,
    model: &Model,
    colors: &ReportPaletteColors,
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
                 objects: serde_json::Value| {
        json!({
            "visualType": visual_type,
            "query": {
                "queryState": {
                    "Category": { "projections": [projection("Column", category)] },
                    "Y": { "projections": [projection("Measure", model.measure_name(measure))] },
                },
                "sortDefinition": sort,
            },
            "objects": objects,
        })
    };
    let off = || literal("false");
    let on = || literal("true");
    let axis_text = |mut properties: serde_json::Value| {
        properties["showAxisTitle"] = off();
        properties["labelColor"] = solid(INK_SOFT);
        properties["fontSize"] = literal("10D");
        json!([{ "properties": properties }])
    };
    let figures = |format: FigureFormat| {
        let mut properties = figure_properties(format);
        properties["show"] = on();
        properties["color"] = solid(INK);
        properties["fontSize"] = literal("10D");
        json!([{ "properties": properties }])
    };
    let outside = |mut labels: serde_json::Value| {
        labels[0]["properties"]["labelPosition"] = text_literal("OutsideEnd");
        labels
    };
    let value_axis = |format: FigureFormat, start: Option<&str>| {
        let mut properties = figure_properties(format);
        properties["gridlineShow"] = on();
        properties["gridlineColor"] = solid(GRID);
        if let Some(edge) = start {
            properties[edge] = literal("0D");
        }
        axis_text(properties)
    };
    let hidden_axis = || json!([{ "properties": { "show": off(), "gridlineShow": off(), "showAxisTitle": off() } }]);
    let categorical = || axis_text(json!({ "axisType": text_literal("Categorical") }));
    let mut body = match (&visual.content, shown) {
        (PlannedContent::Header { title, detail }, _) => {
            let run = |text: &str, size: &str, weight: &str| {
                json!({ "value": text, "textStyle": {
                    "fontWeight": weight, "fontSize": size, "color": CARD_COLOR,
                } })
            };
            json!({
                "visualType": "textbox",
                "objects": { "general": [{ "properties": { "paragraphs": [{ "textRuns": [
                    run(title, "18pt", "bold"),
                    run(&format!("     {detail}"), "12pt", "normal"),
                ] }] } }] },
            })
        }
        (PlannedContent::Card { measure, change }, VisualContent::Card { value, format, .. }) => {
            let mut labels = figure_properties(*format);
            labels["color"] = solid(colors.high);
            labels["fontSize"] = literal(&format!(
                "{}D",
                card_font_size(*value, *format, change.is_some())
            ));
            json!({
                "visualType": "card",
                "query": { "queryState": { "Values": {
                    "projections": [projection("Measure", model.measure_name(measure))]
                } } },
                "objects": {
                    "labels": [{ "properties": labels }],
                    // The name is already in the title.
                    "categoryLabels": [{ "properties": { "show": off() } }],
                },
            })
        }
        (PlannedContent::Bars { column, measure }, VisualContent::Bars { format, .. }) => {
            let name = model.measure_name(measure);
            chart(
                "clusteredBarChart",
                &model.column(column)?.name,
                measure,
                sorted("Measure", name, "Descending"),
                json!({
                    "categoryAxis": categorical(),
                    "valueAxis": hidden_axis(),
                    // Inside a dark bar the figure could not be read.
                    "labels": outside(figures(*format)),
                    // The figures are on the bars: no key for the colour scale.
                    "legend": [{ "properties": { "show": off() } }],
                    // Each bar from light to dark with its own value.
                    "dataPoint": [{
                        "properties": { "fill": { "solid": { "color": { "expr": { "FillRule": {
                            "Input": field("Measure", name),
                            "FillRule": { "linearGradient2": {
                                "min": { "color": text_literal(colors.low)["expr"] },
                                "max": { "color": text_literal(colors.high)["expr"] },
                                "nullColoringStrategy": { "strategy": text_literal("asZero")["expr"] },
                            } },
                        } } } } } },
                        "selector": { "data": [{ "dataViewWildcard": { "matchingOption": 1 } }] },
                    }],
                }),
            )
        }
        (PlannedContent::Share { column, measure }, _) => chart(
            "donutChart",
            &model.column(column)?.name,
            measure,
            sorted("Measure", model.measure_name(measure), "Descending"),
            json!({
                "legend": [{ "properties": {
                    "show": on(), "showTitle": off(),
                    // Below the ring there is no room for it in a low card.
                    "position": text_literal(if visual.height < LOW_CARD { "RightCenter" } else { "Bottom" }),
                    "labelColor": solid(INK), "fontSize": literal("10D"),
                } }],
                "labels": [{ "properties": {
                    "show": on(), "labelStyle": text_literal("Percent of total"),
                    "percentageLabelPrecision": literal("0L"),
                    "color": solid(INK), "fontSize": literal("10D"),
                } }],
                "slices": [{ "properties": { "innerRadiusRatio": literal("62L") } }],
            }),
        ),
        (
            PlannedContent::Columns {
                date,
                period,
                measure,
            },
            VisualContent::Columns { items, format },
        ) => {
            let name = model.period_name(date, *period);
            // Few columns carry their own figure; many need the scale instead.
            let labelled = items.len() <= PREVIEW_BARS;
            let mut objects = json!({
                "categoryAxis": categorical(),
                "valueAxis": if labelled { hidden_axis() } else { value_axis(*format, None) },
                "dataPoint": [{ "properties": { "defaultColor": solid(colors.main) } }],
            });
            if labelled {
                objects["labels"] = outside(figures(*format));
            }
            chart(
                "clusteredColumnChart",
                name,
                measure,
                sorted("Column", name, "Ascending"),
                objects,
            )
        }
        (
            PlannedContent::Line {
                date,
                period,
                measure,
            },
            VisualContent::Line { items, format },
        ) => {
            let name = model.period_name(date, *period);
            chart(
                "areaChart",
                name,
                measure,
                sorted("Column", name, "Ascending"),
                json!({
                    "categoryAxis": axis_text(json!({ "gridlineShow": off() })),
                    "valueAxis": value_axis(*format, zero_edge(items)),
                    "dataPoint": [{ "properties": { "defaultColor": solid(colors.main) } }],
                    "lineStyles": [{ "properties": { "strokeWidth": literal("3L") } }],
                }),
            )
        }
        (PlannedContent::Slicer(column), _) => {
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
                    "header": [{ "properties": { "show": off() } }],
                    "items": [{ "properties": { "fontColor": solid(INK), "textSize": literal("11D") } }],
                },
            })
        }
        (PlannedContent::Table(columns), _) => {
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
                "objects": {
                    "grid": [{ "properties": {
                        "gridVertical": off(), "gridHorizontal": on(),
                        "gridHorizontalColor": solid(GRID), "rowPadding": literal("4D"),
                    } }],
                    "columnHeaders": [{ "properties": {
                        "backColor": solid(colors.desk), "fontColor": solid(INK), "bold": on(),
                        // The columns share the whole width, as in the preview.
                        "columnAdjustment": text_literal("growToFit"),
                    } }],
                    "values": [{ "properties": {
                        "backColorPrimary": solid(CARD_COLOR), "backColorSecondary": solid("#f7faf9"),
                        "fontColorPrimary": solid(INK), "fontColorSecondary": solid(INK),
                    } }],
                    "total": [{ "properties": { "totals": off() } }],
                },
            })
        }
        _ => return Err("No se pudo preparar el informe.".to_owned()),
    };
    body["visualContainerObjects"] = container(visual, model, colors);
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

/// Power BI cuts a line's axis to its own range, so a flat series looks like a
/// collapse. The preview starts at zero; the project pins the same edge, which
/// is the top one when every value is negative.
fn zero_edge(items: &[ReportPoint]) -> Option<&'static str> {
    if items.iter().all(|point| point.value >= 0.0) {
        Some("start")
    } else if items.iter().all(|point| point.value <= 0.0) {
        Some("end")
    } else {
        None
    }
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
    if design.categories.len() > design.template.max_categories()
        || design.other_metrics.len() > MAX_OTHER_METRICS
        || design.table_columns.len() > MAX_TABLE_COLUMNS
    {
        return Err("El diseño del informe no es válido.".to_owned());
    }
    for column in design.shown_columns(true, false) {
        if !schema.contains(column) {
            return Err(format!(
                "La columna '{column}' no está en la copia exportada. Vuelve a diseñar el informe."
            ));
        }
    }
    let visuals = plan_visuals(&plan, design)??;
    let model = Model::new(&schema, &visuals);
    let colors = design.palette.colors();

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
            "themeCollection": {
                "baseTheme": {
                    "name": "CY24SU10",
                    "reportVersionAtImport": { "visual": "1.8.95", "report": "2.0.95", "page": "1.3.95" },
                    "type": "SharedResources",
                },
                "customTheme": {
                    "name": THEME_FILE,
                    "reportVersionAtImport": { "visual": "1.8.95", "report": "2.0.95", "page": "1.3.95" },
                    "type": "RegisteredResources",
                },
            },
            "resourcePackages": [{
                "name": "RegisteredResources",
                "type": "RegisteredResources",
                "items": [{ "name": THEME_FILE, "path": THEME_FILE, "type": "CustomTheme" }],
            }],
            "settings": { "useStylableVisualContainerHeader": true },
        }),
    )?;
    // The colours of the page, also for whatever the person adds later.
    add(
        format!("Informe.Report/StaticResources/RegisteredResources/{THEME_FILE}"),
        json!({
            "name": "Columnia",
            "dataColors": colors.series,
            "foreground": INK,
            "background": CARD_COLOR,
            "tableAccent": colors.main,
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
            "displayName": clean_title(design.title.as_deref())
                .unwrap_or_else(|| design.template.title().to_owned()),
            "displayOption": "FitToPage",
            "height": PAGE_HEIGHT,
            "width": PAGE_WIDTH,
            "objects": {
                "background": [{ "properties": { "color": solid(colors.desk), "transparency": literal("0D") } }],
            },
        }),
    )?;
    for (index, visual) in visuals.iter().enumerate() {
        let shown = preview_content(&plan, visual)?;
        let document = visual_document(index, visual, &shown, &model, colors)?;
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
