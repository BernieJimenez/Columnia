//! «Diseñar el informe»: the pages Columnia can draw for Power BI. One plan
//! decides the visuals of a template; the preview fills it with the prepared
//! data and the project (`.pbip`: PBIR report and TMDL model) is written from
//! the same plan over the exported Parquet, so both show the same figures.

use super::report_words::{split, words};
use super::*;
use chrono::Datelike;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::rc::Rc;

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
/// Lines of a comparison table that fit in a low card.
const PREVIEW_BREAKDOWN: usize = 5;
const PREVIEW_ROWS: usize = 14;
/// Averages closer than this, relative to the largest, look the same drawn
/// from zero: a chart of them says nothing, and one cut to its range would lie.
const EVEN: f64 = 0.05;
/// Columns by period that still read as columns.
const MAX_PERIOD_COLUMNS: usize = 24;
/// Below this width a second line holds one note.
const NARROW_CARD: u32 = 500;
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
    pub(super) fn column(&self) -> Option<&String> {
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

/// The limits of every design, whoever sends or stores it.
pub(crate) fn validate_report_design(design: &ReportDesign) -> Result<(), String> {
    if design.categories.len() > design.template.max_categories()
        || design.other_metrics.len() > MAX_OTHER_METRICS
        || design.table_columns.len() > MAX_TABLE_COLUMNS
    {
        return Err("El diseño del informe no es válido.".to_owned());
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPreview {
    /// What in the data can make its figures mislead.
    pub(super) checks: Vec<super::data_checks::DataCheck>,
    design: ReportDesign,
    width: u32,
    height: u32,
    /// Empty when `unavailable` says what the template lacks.
    visuals: Vec<ReportVisual>,
    unavailable: Option<&'static str>,
    /// Columns the summary has no place for, so nobody takes it for everything.
    left_out: Vec<String>,
    /// The region whose separators Power BI writes figures with.
    locale: String,
    options: ReportOptions,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportOptions {
    measures: Vec<String>,
    /// As in Gráficos: by importance, the natural figure of a column first.
    metrics: Vec<ReportMetric>,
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
    /// What the data say of it: «Casi igual todos los meses: de 49,94 a 50,01».
    notes: Vec<ShownNote>,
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
        /// The figure of the page's measure, on a card of its colour.
        main: bool,
    },
    Bars {
        items: Vec<ReportPoint>,
        more_count: usize,
        /// Smallest value of every bar, also of the ones left out: it is the
        /// light end of the colour scale.
        lowest: f64,
        /// All about the same: one colour, or the scale would tell them apart.
        even: bool,
        format: FigureFormat,
    },
    Share {
        items: Vec<ReportPoint>,
    },
    /// Every measure of the page by category, with the part of the rows.
    Breakdown {
        columns: Vec<String>,
        rows: Vec<BreakdownRow>,
        more_count: usize,
        formats: Vec<FigureFormat>,
    },
    Columns {
        items: Vec<ReportPoint>,
        format: FigureFormat,
    },
    Line {
        items: Vec<ReportPoint>,
        /// Hardly changes: a line with its points, not a solid block.
        even: bool,
        format: FigureFormat,
    },
    Slicer {
        values: Vec<String>,
        more_count: usize,
    },
    Table {
        columns: Vec<String>,
        /// Whether each column holds numbers, which read aligned to the right.
        numeric: Vec<bool>,
        rows: Vec<Vec<Option<String>>>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BreakdownRow {
    label: String,
    /// Part of the rows, from 0 to 1.
    share: f64,
    values: Vec<Option<f64>>,
}

/// A note as the preview writes it, with the numbers apart for its language.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum ShownNote {
    Text {
        text: String,
    },
    /// «De 0 a 100».
    Range {
        before: String,
        from: f64,
        to: f64,
        decimals: u8,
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

    fn plural(self) -> &'static str {
        match self {
            Self::Day => "días",
            Self::Month => "meses",
            Self::Quarter => "trimestres",
            Self::Year => "años",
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
    /// Part of the rows with each value of a column.
    Portion(String),
}

impl Measure {
    /// Name of the measure in the Power BI model, with no doubt about what it does.
    fn model_name(&self) -> String {
        match self {
            Self::Rows => "Filas".to_owned(),
            Self::Distinct(column) => format!("Valores distintos de {column}"),
            Self::Sum(column) => format!("Suma de {column}"),
            Self::Average(column) => format!("Promedio de {column}"),
            Self::Portion(column) => format!("Parte de las filas por {column}"),
        }
    }

    /// The name over a narrow column, where every figure is an average.
    fn heading(&self) -> String {
        match self {
            Self::Average(column) => sentence_case(column),
            _ => self.title(),
        }
    }

    /// The name a reader needs: the column itself. The subtitle says the rest.
    fn title(&self) -> String {
        match self {
            Self::Rows => "Filas".to_owned(),
            Self::Distinct(column) => format!("{} (distintos)", sentence_case(column)),
            Self::Sum(column) => sentence_case(column),
            Self::Average(column) => format!("{} promedio", sentence_case(column)),
            Self::Portion(_) => "% de filas".to_owned(),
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
            Self::Portion(_) => "Parte de las filas",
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

    /// The whole percentage between both periods. `None` when it would say
    /// nothing: no figure, a base that is not positive or a jump of ten times.
    fn percent(&self, figures: &Figures, measure: &Measure) -> Result<Option<i64>, String> {
        let days = figures.days(&self.date)?;
        let between = |from: NaiveDate, to: NaiveDate| {
            let within = days
                .iter()
                .filter(|group| group.day.is_some_and(|day| from <= day && day < to));
            figures.total(within.map(|group| &group.tallies), measure)
        };
        let current = between(self.start, self.end);
        let base = between(self.previous, self.start);
        let (Some(current), Some(base)) = (current, base) else {
            return Ok(None);
        };
        // Power BI counts no rows as a blank.
        if base <= 0.0 || (*measure == Measure::Rows && current == 0.0) {
            return Ok(None);
        }
        let percent = ((current / base - 1.0) * 100.0).round();
        Ok((percent.abs() < 1_000.0).then_some(percent as i64))
    }

    /// The comparison as the card writes it.
    fn text(&self, figures: &Figures, measure: &Measure) -> Result<Option<String>, String> {
        let (before, after) = self.words();
        Ok(self
            .percent(figures, measure)?
            .map(|percent| match percent {
                0 => format!("{before}0 %{after}"),
                percent => format!("{before}{percent:+} %{after}"),
            }))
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

/// Every day a date column holds.
fn unique_days(figures: &Figures, date: &str) -> Result<Vec<NaiveDate>, String> {
    let days = figures.days(date)?;
    Ok(days.iter().filter_map(|group| group.day).collect())
}

/// First day after the data. A figure a month, dated always on the same day
/// (the 1st, the 15th, the last one), stands for the whole month.
fn covered_until(dates: &[NaiveDate]) -> Option<NaiveDate> {
    let last = dates.iter().max()?;
    let first_of_month = dates.iter().all(|date| date.day() == 1);
    let same_day = dates.iter().all(|date| date.day() == last.day());
    let month_ends = dates
        .iter()
        .all(|date| date.succ_opt().is_some_and(|next| next.day() == 1));
    let spread = dates.iter().any(|date| date != last);
    if first_of_month || spread && (same_day || month_ends) {
        let yearly = dates.iter().all(|date| date.month() == last.month());
        let start = if yearly {
            NaiveDate::from_ymd_opt(last.year(), 1, 1)
        } else {
            last.with_day(1)
        };
        start?.checked_add_months(chrono::Months::new(if yearly { 12 } else { 1 }))
    } else {
        last.succ_opt()
    }
}

/// Days without data at the end of a period that still leave it whole: a
/// weekend closes a month, the holidays a year. More of them would pass off a
/// cut as a fall.
fn is_whole(covered: NaiveDate, end: NaiveDate, period: Period) -> bool {
    let allowed = match period {
        Period::Day => 0,
        Period::Month => 3,
        Period::Quarter => 5,
        Period::Year => 7,
    };
    end.signed_duration_since(covered).num_days() <= allowed
}

/// «jul 2023 solo llega al día 1»: a period cut short looks like a fall.
fn cut_short(figures: &Figures, date: &str, period: Period) -> Result<Option<String>, String> {
    let dates = unique_days(figures, date)?;
    let text = || {
        let last = *dates.iter().max()?;
        let (month, length) = match period {
            Period::Day => return None,
            Period::Month => (last.month(), 1),
            Period::Quarter => (last.month0() / 3 * 3 + 1, 3),
            Period::Year => (1, 12),
        };
        let start = NaiveDate::from_ymd_opt(last.year(), month, 1)?;
        let end = start.checked_add_months(chrono::Months::new(length))?;
        let short = MONTHS[last.month0() as usize];
        (!is_whole(covered_until(&dates)?, end, period)).then(|| match period {
            Period::Month => format!("{short} {} solo llega al día {}", last.year(), last.day()),
            _ => format!("{} solo llega al {} {short}", period.of(last), last.day()),
        })
    };
    Ok(text())
}

/// The last two whole periods with dates, if the data reach that far back.
fn last_change(figures: &Figures, date: &str, period: Period) -> Result<Option<Change>, String> {
    // Two periods of a minority of the rows say nothing about the rest.
    if without_date(figures, date)?.is_some_and(|share| share > 0.5) {
        return Ok(None);
    }
    let dates = unique_days(figures, date)?;
    let (Some(first), Some(last)) = (dates.iter().min(), dates.iter().max()) else {
        return Ok(None);
    };
    let yearly = period == Period::Year;
    let step = chrono::Months::new(if yearly { 12 } else { 1 });
    let start_of = |date: NaiveDate| {
        let month = if yearly { 1 } else { date.month() };
        NaiveDate::from_ymd_opt(date.year(), month, 1)
    };
    let covered = covered_until(&dates);
    let change = || {
        let mut start = start_of(*last)?;
        let mut end = start.checked_add_months(step)?;
        let compared = if yearly { Period::Year } else { Period::Month };
        if !is_whole(covered?, end, compared) {
            end = start;
            start = start.checked_sub_months(step)?;
        }
        let previous = start.checked_sub_months(step)?;
        // From the first working day, as it reaches the last one.
        is_whole(previous, *first, compared).then(|| Change {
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
        main: bool,
    },
    Bars {
        column: String,
        measure: Measure,
        even: bool,
        /// Months, hours… in their own order instead of by size.
        natural: bool,
    },
    /// Every measure by category, when a chart of one would show equal bars.
    Breakdown {
        column: String,
        measures: Vec<Measure>,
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
        even: bool,
    },
    Slicer(String),
    Table(Vec<String>),
}

/// What the data say of a visual, in its second line. In Power BI it is a
/// measure, so it stays true when the page is filtered.
#[derive(Clone, Debug, PartialEq)]
enum Note {
    /// «De 0 a 100»: the smallest and the largest value of a column.
    Range { column: String, from: f64, to: f64 },
    /// «Casi igual todos los meses: de 49,94 a 50,01».
    Even { from: f64, to: f64 },
    /// «jul 2023 solo llega al día 1».
    CutShort(String),
    /// «Sin este dato: 10 % de las filas»: what the chart leaves out.
    Missing { share: f64 },
}

fn range_decimals(from: f64, to: f64) -> u8 {
    if to - from >= 10.0 {
        0
    } else {
        FigureFormat::full([from, to].into_iter()).decimals
    }
}

impl Note {
    fn shown(&self, content: &PlannedContent) -> ShownNote {
        match self {
            Self::Range { from, to, .. } => ShownNote::Range {
                before: "De".to_owned(),
                from: *from,
                to: *to,
                decimals: range_decimals(*from, *to),
            },
            Self::Even { from, to } => ShownNote::Range {
                before: content.even_words(),
                from: *from,
                to: *to,
                decimals: FigureFormat::full([*from, *to].into_iter()).decimals,
            },
            Self::CutShort(text) => ShownNote::Text { text: text.clone() },
            Self::Missing { share } => {
                let part = match (share * 100.0).round() as i64 {
                    0 => "menos del 1".to_owned(),
                    percent => percent.to_string(),
                };
                ShownNote::Text {
                    text: format!("{} {part} % de las filas", content.missing_words()),
                }
            }
        }
    }
}

impl PlannedContent {
    fn even_words(&self) -> String {
        match self {
            Self::Line { period, .. } | Self::Columns { period, .. } => {
                format!("Casi igual todos los {}: de", period.plural())
            }
            _ => "Casi igual: de".to_owned(),
        }
    }

    fn missing_words(&self) -> &'static str {
        match self {
            Self::Line { .. } | Self::Columns { .. } => "Sin fecha:",
            _ => "Sin este dato:",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct PlannedVisual {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    /// The title says it all: no second line, which leaves room for the data.
    single_title: bool,
    notes: Vec<Note>,
    content: PlannedContent,
}

impl PlannedVisual {
    fn title(&self) -> String {
        match &self.content {
            PlannedContent::Header { title, .. } => title.clone(),
            PlannedContent::Card { measure, .. } if self.single_title => measure.card_title(),
            PlannedContent::Card { measure, .. } => measure.title(),
            PlannedContent::Bars {
                column, measure, ..
            }
            | PlannedContent::Share { column, measure } => {
                format!("{} por {}", measure.title(), in_sentence(column))
            }
            PlannedContent::Breakdown { column, .. } => format!("Por {}", in_sentence(column)),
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
            PlannedContent::Bars {
                measure, natural, ..
            } => format!(
                "{}, {}",
                measure.calculation(),
                if *natural {
                    "en su orden"
                } else {
                    "de mayor a menor"
                }
            ),
            PlannedContent::Columns {
                period, measure, ..
            }
            | PlannedContent::Line {
                period, measure, ..
            } => format!("{} de cada {}", measure.calculation(), period.label()),
            PlannedContent::Table(_) => "En el orden del archivo".to_owned(),
            PlannedContent::Slicer(_)
            | PlannedContent::Share { .. }
            | PlannedContent::Breakdown { .. } => return None,
        })
    }

    fn column(&self) -> Option<&String> {
        match &self.content {
            PlannedContent::Bars { column, .. }
            | PlannedContent::Share { column, .. }
            | PlannedContent::Breakdown { column, .. }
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
            PlannedContent::Breakdown { .. } => {
                return vec![ReportEdit::Category, ReportEdit::Metric]
            }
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
            Measure::Distinct(_) | Measure::Portion(_) => false,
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
fn date_bounds(figures: &Figures, column: &str) -> Result<Option<(NaiveDate, NaiveDate)>, String> {
    let days = unique_days(figures, column)?;
    Ok(days.iter().min().copied().zip(days.iter().max().copied()))
}

fn line_period((first, last): (NaiveDate, NaiveDate)) -> Period {
    match last.signed_duration_since(first).num_days() {
        ..=92 => Period::Day,
        93..=1_830 => Period::Month,
        _ => Period::Year,
    }
}

/// The visuals of a design, in reading order.
///
/// The inner error is what the template lacks to be drawn with these data.
fn plan_visuals(
    figures: &Figures,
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
            notes: Vec::new(),
            content,
        });
    };
    let bars = |column: &String| PlannedContent::Bars {
        column: column.clone(),
        measure: measure.clone(),
        even: false,
        natural: false,
    };
    let period = match design.date.as_deref() {
        Some(date) => {
            date_bounds(figures, date)?.map(|bounds| (date.to_owned(), line_period(bounds)))
        }
        None => None,
    };
    let line = period.as_ref().map(|(date, period)| PlannedContent::Line {
        date: date.clone(),
        period: *period,
        measure: measure.clone(),
        even: false,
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
                Some((date, period)) => last_change(figures, date, *period)?,
                None => None,
            };
            let measures = summary_cards(design);
            let main = measures.iter().position(|card| match card {
                Measure::Sum(column) | Measure::Average(column) => {
                    design.metric.column() == Some(column)
                }
                _ => design.metric == ReportMetric::Rows,
            });
            let mut cards = Vec::new();
            for (index, measure) in measures.into_iter().enumerate() {
                let mut change = change
                    .clone()
                    .filter(|_| !matches!(measure, Measure::Distinct(_)));
                // «0 % vs may» under an average says less than its range.
                if let (Measure::Average(_), Some(known)) = (&measure, &change) {
                    if matches!(known.percent(figures, &measure)?, None | Some(0)) {
                        change = None;
                    }
                }
                cards.push(PlannedContent::Card {
                    measure,
                    change,
                    main: main == Some(index),
                });
            }
            // The second line of a figure takes a line of its own.
            let two_lines = cards.iter().any(|card| {
                matches!(
                    card,
                    PlannedContent::Card {
                        change: Some(_),
                        ..
                    } | PlannedContent::Card {
                        measure: Measure::Average(_),
                        ..
                    }
                )
            });
            let card_height = if two_lines { 108 } else { 96 };
            for (x, width, card) in shared_row(vec![1; cards.len()], cards) {
                place(x, 0, width, card_height, card);
            }
            let rows = summary_charts(figures, design, line, period.as_ref())?;
            // One table is left with the averages the ring does not tell.
            let tables = rows
                .iter()
                .flat_map(|(_, charts)| charts)
                .filter(|chart| matches!(chart, PlannedContent::Breakdown { .. }))
                .count();
            let top = card_height + GAP;
            let count = rows.len() as u32;
            let mut ring = false;
            for (index, (weights, charts)) in rows.into_iter().enumerate() {
                let height = (BODY_HEIGHT - top - GAP * (count - 1)) / count;
                let y = top + index as u32 * (height + GAP);
                for (x, width, mut chart) in shared_row(weights, charts) {
                    // One ring a page, where the parts of a whole are few.
                    let parts = match &chart {
                        PlannedContent::Bars {
                            column, measure, ..
                        } => Some((column.clone(), measure.clone())),
                        PlannedContent::Breakdown { column, .. } if tables > 1 => {
                            Some((column.clone(), Measure::Rows))
                        }
                        _ => None,
                    };
                    if let Some((column, measure)) = parts {
                        if !ring
                            && width <= MAX_SHARE_WIDTH
                            && is_share(figures, &column, &measure)?
                        {
                            ring = true;
                            chart = PlannedContent::Share { column, measure };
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
    for visual in &mut visuals {
        annotate(figures, visual)?;
    }
    visuals.insert(
        0,
        PlannedVisual {
            x: 0,
            y: 0,
            width: PAGE_WIDTH,
            height: HEADER_HEIGHT,
            single_title: false,
            notes: Vec::new(),
            content: PlannedContent::Header {
                title: heading,
                detail,
            },
        },
    );
    Ok(Ok(visuals))
}

/// The smallest and largest figure when they are about the same. Only averages:
/// equal parts of a total are what a chart of parts is there to show.
fn even_range(points: &[ReportPoint], measure: &Measure) -> Option<(f64, f64)> {
    if !matches!(measure, Measure::Average(_)) || points.len() < 2 {
        return None;
    }
    let values = || points.iter().map(|point| point.value);
    let from = values().fold(f64::INFINITY, f64::min);
    let to = values().fold(f64::NEG_INFINITY, f64::max);
    (to - from <= EVEN * from.abs().max(to.abs())).then_some((from, to))
}

/// Part of the rows without a value, if there is any.
fn missing_share<'t>(groups: impl Iterator<Item = (bool, &'t Vec<Tally>)>) -> Option<f64> {
    let (mut rows, mut missing) = (0, 0);
    for (empty, tallies) in groups {
        rows += tallies[0].rows;
        missing += if empty { tallies[0].rows } else { 0 };
    }
    (missing > 0).then(|| missing as f64 / rows as f64)
}

fn without_category(figures: &Figures, column: &str) -> Result<Option<f64>, String> {
    let groups = figures.categories(column)?;
    Ok(missing_share(
        groups
            .iter()
            .map(|group| (group.label.is_none(), &group.tallies)),
    ))
}

fn without_date(figures: &Figures, date: &str) -> Result<Option<f64>, String> {
    let groups = figures.days(date)?;
    Ok(missing_share(
        groups
            .iter()
            .map(|group| (group.day.is_none(), &group.tallies)),
    ))
}

/// Reads what the second line of a visual says of its data.
fn annotate(figures: &Figures, visual: &mut PlannedVisual) -> Result<(), String> {
    let mut notes = Vec::new();
    let mut without = None;
    match &mut visual.content {
        PlannedContent::Card {
            measure: Measure::Average(column),
            change: None,
            ..
        } if visual.single_title => {
            let number = col(column.as_str()).cast(DataType::Float64);
            let frame = collect(
                figures
                    .plan
                    .clone()
                    .select([number.clone().min().alias("from"), number.max().alias("to")]),
            )?;
            let read = |name: &str| frame.column(name).ok()?.f64().ok()?.get(0);
            if let Some((from, to)) = read("from").zip(read("to")) {
                notes.push(Note::Range {
                    column: column.clone(),
                    from,
                    to,
                });
            }
        }
        PlannedContent::Bars {
            column,
            measure,
            even,
            natural,
        } => {
            let points = by_category(figures, column, measure)?;
            // Power BI sorts a text column letter by letter: only numbers.
            *natural = points.len() <= bar_slots(visual.height)
                && figures
                    .plan
                    .clone()
                    .collect_schema()
                    .map_err(|error| format!("No se pudo leer la tabla del informe: {error}"))?
                    .get(column.as_str())
                    .is_some_and(DataType::is_primitive_numeric)
                && natural_order(
                    column,
                    points.iter().filter_map(|point| point.label.as_deref()),
                );
            if let Some((from, to)) = even_range(&points, measure) {
                *even = true;
                notes.push(Note::Even { from, to });
            }
            without = without_category(figures, column)?;
        }
        PlannedContent::Share { column, .. } | PlannedContent::Breakdown { column, .. } => {
            without = without_category(figures, column)?;
        }
        PlannedContent::Line {
            date,
            period,
            measure,
            even,
        } => {
            let points = by_period(figures, date, *period, measure)?;
            if let Some((from, to)) = even_range(&points, measure) {
                *even = true;
                notes.push(Note::Even { from, to });
            }
            if matches!(measure, Measure::Rows | Measure::Sum(_)) {
                notes.extend(cut_short(figures, date, *period)?.map(Note::CutShort));
            }
            without = without_date(figures, date)?;
        }
        PlannedContent::Columns {
            date,
            period,
            measure,
        } => {
            let points = by_period(figures, date, *period, measure)?;
            notes.extend(even_range(&points, measure).map(|(from, to)| Note::Even { from, to }));
            if matches!(measure, Measure::Rows | Measure::Sum(_)) {
                notes.extend(cut_short(figures, date, *period)?.map(Note::CutShort));
            }
            without = without_date(figures, date)?;
        }
        _ => {}
    }
    notes.extend(without.map(|share| Note::Missing { share }));
    if visual.width < NARROW_CARD {
        notes.truncate(1);
    }
    visual.notes = notes;
    Ok(())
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
        // The total of an average says nothing: adding up the prices of every
        // car gave a figure of thousands of millions.
        ReportMetric::Sum { column } if room >= 2 => {
            cards.push(Measure::Sum(column.clone()));
            cards.push(Measure::Average(column.clone()));
        }
        metric => cards.push(Measure::from(metric)),
    }
    cards.extend(others);
    cards
}

/// The share of the width of each chart of a row, and the charts.
type ChartRow = (Vec<u32>, Vec<PlannedContent>);

/// The charts of the summary by rows, with the share of the width of each one.
///
/// First the main measure over time and by every category; the other measures
/// take the places left, so a dataset with few columns still fills the page.
///
/// Averages that hardly change make equal bars and a solid block. Then each
/// category gets a table with every measure, and the wide place goes to the
/// rows of each period, which do say something.
fn summary_charts(
    figures: &Figures,
    design: &ReportDesign,
    mut line: Option<PlannedContent>,
    period: Option<&(String, Period)>,
) -> Result<Vec<ChartRow>, String> {
    let by = |measure: &Measure| {
        let measure = measure.clone();
        design
            .categories
            .iter()
            .map(move |column| PlannedContent::Bars {
                column: column.clone(),
                measure: measure.clone(),
                even: false,
                natural: false,
            })
    };
    let main = Measure::from(&design.metric);
    let others = design.other_metrics.iter().map(Measure::from);
    let others = others.collect::<Vec<_>>();
    let mut charts = by(&main).collect::<Vec<_>>();
    // With four categories every other place is taken.
    if let Some((date, period)) = period.filter(|_| charts.len() < 4) {
        let points = by_period(figures, date, *period, &main)?;
        if even_range(&points, &main).is_some() {
            let rows = if *period == Period::Day || points.len() > MAX_PERIOD_COLUMNS {
                PlannedContent::Line {
                    date: date.clone(),
                    period: *period,
                    measure: Measure::Rows,
                    even: false,
                }
            } else {
                PlannedContent::Columns {
                    date: date.clone(),
                    period: *period,
                    measure: Measure::Rows,
                }
            };
            charts.extend(line.replace(rows));
        }
    }
    if let Some((date, period)) = period {
        charts.extend(others.iter().map(|measure| PlannedContent::Line {
            date: date.clone(),
            period: *period,
            measure: measure.clone(),
            even: false,
        }));
    }
    charts.extend(others.iter().flat_map(by));
    // Two rows of three places; the main line takes two of them.
    let dated = line.is_some();
    let most = if dated { 4 } else { 6 };
    let mut distinct = Vec::new();
    for mut chart in charts {
        if let PlannedContent::Bars {
            column, measure, ..
        } = &chart
        {
            if even_range(&by_category(figures, column, measure)?, measure).is_some() {
                chart = PlannedContent::Breakdown {
                    column: column.clone(),
                    measures: std::iter::once(&main).chain(&others).cloned().collect(),
                };
            }
        }
        // The table of a column already holds every measure.
        if !distinct.contains(&chart) {
            distinct.push(chart);
        }
        if distinct.len() == most {
            break;
        }
    }
    let mut charts = distinct;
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
    Ok(rows
        .iter()
        .map(|weights| {
            let row = charts.by_ref().take(weights.len()).collect();
            (weights.to_vec(), row)
        })
        .collect())
}

/// Whether the values of a column are few parts of one whole. An average is not
/// a whole, and a negative part has no place in a ring.
fn is_share(figures: &Figures, column: &str, measure: &Measure) -> Result<bool, String> {
    if !matches!(measure, Measure::Rows | Measure::Sum(_)) {
        return Ok(false);
    }
    let items = by_category(figures, column, measure)?;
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
            Measure::Rows | Measure::Distinct(_) | Measure::Portion(_) => self.rows as f64,
            Measure::Sum(_) if self.numbers > 0 => self.sum,
            Measure::Average(_) if self.numbers > 0 => self.sum / self.numbers as f64,
            _ => return None,
        };
        value.is_finite().then_some(value)
    }
}

/// The tallies of every measured column in one group.
struct CategoryGroup {
    /// `None` for the rows without a value.
    label: Option<String>,
    tallies: Vec<Tally>,
}

struct DayGroup {
    /// `None` for the rows without a date.
    day: Option<NaiveDate>,
    tallies: Vec<Tally>,
}

/// The prepared data grouped once by each column of the design. Every chart,
/// note and key figure is read from these groups: with millions of rows, asking
/// again for each of them would make the preview wait for seconds.
struct Figures<'a> {
    plan: &'a LazyFrame,
    /// The columns the design adds up or averages.
    measured: Vec<String>,
    categories: RefCell<HashMap<String, Rc<Vec<CategoryGroup>>>>,
    days: RefCell<HashMap<String, Rc<Vec<DayGroup>>>>,
    everything: OnceCell<Vec<Tally>>,
}

impl<'a> Figures<'a> {
    fn new(plan: &'a LazyFrame, design: &ReportDesign) -> Self {
        let mut measured = Vec::new();
        for metric in std::iter::once(&design.metric).chain(&design.other_metrics) {
            if let Some(column) = metric.column().filter(|column| !measured.contains(*column)) {
                measured.push(column.clone());
            }
        }
        Self::of(plan, measured)
    }

    fn of_metric(plan: &'a LazyFrame, metric: &ReportMetric) -> Self {
        Self::of(plan, metric.column().cloned().into_iter().collect())
    }

    fn of(plan: &'a LazyFrame, measured: Vec<String>) -> Self {
        Self {
            plan,
            measured,
            categories: RefCell::default(),
            days: RefCell::default(),
            everything: OnceCell::new(),
        }
    }

    fn expressions(&self) -> Vec<Expr> {
        let mut expressions = vec![len().cast(DataType::UInt64).alias("rows")];
        for (index, column) in self.measured.iter().enumerate() {
            let number = col(column.as_str()).cast(DataType::Float64);
            expressions.push(number.clone().sum().alias(format!("sum{index}")));
            let numbers = number.count().cast(DataType::UInt64);
            expressions.push(numbers.alias(format!("numbers{index}")));
        }
        expressions
    }

    /// The tallies of each group: first the rows alone, then every measured column.
    fn tallies(&self, frame: &DataFrame) -> Result<Vec<Vec<Tally>>, String> {
        let read = || -> PolarsResult<Vec<Vec<Tally>>> {
            let rows = frame.column("rows")?.u64()?;
            let mut groups = (0..frame.height())
                .map(|index| {
                    vec![Tally {
                        rows: rows.get(index).unwrap_or(0),
                        ..Tally::default()
                    }]
                })
                .collect::<Vec<_>>();
            for column in 0..self.measured.len() {
                let sums = frame.column(&format!("sum{column}"))?.f64()?;
                let numbers = frame.column(&format!("numbers{column}"))?.u64()?;
                for (index, group) in groups.iter_mut().enumerate() {
                    group.push(Tally {
                        rows: group[0].rows,
                        sum: sums.get(index).unwrap_or(0.0),
                        numbers: numbers.get(index).unwrap_or(0),
                    });
                }
            }
            Ok(groups)
        };
        read().map_err(|error| format!("No se pudo calcular el informe: {error}"))
    }

    /// The figure of one group, or of several added up.
    fn total<'t>(
        &self,
        groups: impl Iterator<Item = &'t Vec<Tally>>,
        measure: &Measure,
    ) -> Option<f64> {
        let place = match measure {
            Measure::Sum(column) | Measure::Average(column) => {
                self.measured.iter().position(|known| known == column)? + 1
            }
            _ => 0,
        };
        let mut total = Tally::default();
        for tallies in groups {
            total.add(tallies[place]);
        }
        total.value(measure)
    }

    /// The rows by each value of `column`, also those without one.
    fn categories(&self, column: &str) -> Result<Rc<Vec<CategoryGroup>>, String> {
        if let Some(known) = self.categories.borrow().get(column) {
            return Ok(known.clone());
        }
        let mut expressions = self.expressions();
        expressions.push(col(column).cast(DataType::String).first().alias("label"));
        let frame = collect(
            self.plan
                .clone()
                .group_by([category_key(column).alias("key")])
                .agg(expressions),
        )?;
        let labels = frame
            .column("label")
            .and_then(|column| column.str().cloned())
            .map_err(|error| format!("No se pudo agrupar '{column}': {error}"))?;
        let groups = labels
            .iter()
            .zip(self.tallies(&frame)?)
            .map(|(label, tallies)| CategoryGroup {
                label: label.map(str::to_owned),
                tallies,
            })
            .collect::<Vec<_>>();
        let groups = Rc::new(groups);
        let mut known = self.categories.borrow_mut();
        known.insert(column.to_owned(), groups.clone());
        Ok(groups)
    }

    /// The rows by each day of `date`, also those without one.
    fn days(&self, date: &str) -> Result<Rc<Vec<DayGroup>>, String> {
        if let Some(known) = self.days.borrow().get(date) {
            return Ok(known.clone());
        }
        let frame = collect(
            self.plan
                .clone()
                .group_by([days(date).alias("day")])
                .agg(self.expressions()),
        )?;
        let day = frame
            .column("day")
            .and_then(|column| column.i32().cloned())
            .map_err(|error| format!("No se pudo leer la columna '{date}': {error}"))?;
        let groups = day
            .iter()
            .zip(self.tallies(&frame)?)
            .map(|(day, tallies)| DayGroup {
                day: day.and_then(date_of),
                tallies,
            })
            .collect::<Vec<_>>();
        let groups = Rc::new(groups);
        self.days
            .borrow_mut()
            .insert(date.to_owned(), groups.clone());
        Ok(groups)
    }

    /// The figure of every row.
    fn whole(&self, measure: &Measure) -> Result<Option<f64>, String> {
        if self.everything.get().is_none() {
            let frame = collect(self.plan.clone().select(self.expressions()))?;
            let tallies = self.tallies(&frame)?.pop().unwrap_or_default();
            let _ = self.everything.set(tallies);
        }
        Ok(self.total(self.everything.get().into_iter(), measure))
    }
}

/// The measure of each value of `column`, largest first. Rows without a value
/// are no category: the note of the visual says how many there are.
fn by_category(
    figures: &Figures,
    column: &str,
    measure: &Measure,
) -> Result<Vec<ReportPoint>, String> {
    let groups = figures.categories(column)?;
    let mut points = groups
        .iter()
        .filter_map(|group| {
            Some(ReportPoint {
                label: Some(group.label.clone()?),
                value: figures.total(std::iter::once(&group.tallies), measure)?,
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

/// The measure of each period, in date order, without the rows with no date.
fn by_period(
    figures: &Figures,
    date: &str,
    period: Period,
    measure: &Measure,
) -> Result<Vec<ReportPoint>, String> {
    let days = figures.days(date)?;
    let mut periods = BTreeMap::<String, Vec<&Vec<Tally>>>::new();
    for group in days.iter() {
        if let Some(day) = group.day {
            periods
                .entry(period.of(day))
                .or_default()
                .push(&group.tallies);
        }
    }
    Ok(periods
        .into_iter()
        .filter_map(|(label, tallies)| {
            Some(ReportPoint {
                label: Some(label),
                value: figures.total(tallies.into_iter(), measure)?,
            })
        })
        .collect())
}

/// Bars the preview draws in a card of this height.
fn bar_slots(height: u32) -> usize {
    if height < LOW_CARD {
        PREVIEW_BARS_LOW
    } else {
        PREVIEW_BARS
    }
}

fn card_value(figures: &Figures, measure: &Measure) -> Result<Option<f64>, String> {
    match measure {
        // Power BI counts the blank as one more value.
        Measure::Distinct(column) => Ok(Some(figures.categories(column)?.len() as f64)),
        _ => figures.whole(measure),
    }
}

fn table_rows(figures: &Figures, columns: &[String]) -> Result<Vec<Vec<Option<String>>>, String> {
    let cells = columns
        .iter()
        .map(|column| col(column.as_str()).cast(DataType::String))
        .collect::<Vec<_>>();
    let frame = collect(
        figures
            .plan
            .clone()
            .limit(PREVIEW_ROWS as IdxSize)
            .select(cells),
    )?;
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

fn preview_content(figures: &Figures, visual: &PlannedVisual) -> Result<VisualContent, String> {
    Ok(match &visual.content {
        PlannedContent::Header { .. } => VisualContent::Header,
        PlannedContent::Card {
            measure,
            change,
            main,
        } => {
            let value = card_value(figures, measure)?;
            // Whole, to the last digit: a key figure is never shortened.
            VisualContent::Card {
                value,
                format: FigureFormat::full(value.into_iter()),
                change: match change {
                    Some(change) => change.text(figures, measure)?,
                    None => None,
                },
                main: *main,
            }
        }
        PlannedContent::Bars {
            column,
            measure,
            even,
            natural,
        } => {
            let mut items = by_category(figures, column, measure)?;
            let fits = bar_slots(visual.height);
            let more_count = items.len().saturating_sub(fits);
            let lowest = items.last().map_or(0.0, |point| point.value);
            if *natural {
                items.sort_by_key(|point| point.label.as_deref()?.parse::<i64>().ok());
            }
            let format = FigureFormat::full(items.iter().map(|point| point.value));
            items.truncate(fits);
            VisualContent::Bars {
                items,
                more_count,
                lowest,
                even: *even,
                format,
            }
        }
        PlannedContent::Breakdown { column, measures } => {
            let rows = by_category(figures, column, &Measure::Rows)?;
            let total = rows.iter().map(|point| point.value).sum::<f64>();
            let values = measures
                .iter()
                .map(|measure| by_category(figures, column, measure))
                .collect::<Result<Vec<_>, _>>()?;
            let key = |label: &Option<String>| label.as_deref().unwrap_or_default().to_lowercase();
            let fits = if visual.height < LOW_CARD {
                PREVIEW_BREAKDOWN
            } else {
                PREVIEW_BARS
            };
            VisualContent::Breakdown {
                columns: [
                    sentence_case(column),
                    Measure::Portion(column.clone()).heading(),
                ]
                .into_iter()
                .chain(measures.iter().map(Measure::heading))
                .collect(),
                formats: values
                    .iter()
                    .map(|points| FigureFormat::full(points.iter().map(|point| point.value)))
                    .collect(),
                more_count: rows.len().saturating_sub(fits),
                rows: rows
                    .iter()
                    .take(fits)
                    .map(|row| BreakdownRow {
                        label: row.label.clone().unwrap_or_default(),
                        share: row.value / total,
                        values: values
                            .iter()
                            .map(|points| {
                                points
                                    .iter()
                                    .find(|point| key(&point.label) == key(&row.label))
                                    .map(|point| point.value)
                            })
                            .collect(),
                    })
                    .collect(),
            }
        }
        PlannedContent::Share { column, measure } => VisualContent::Share {
            items: by_category(figures, column, measure)?,
        },
        PlannedContent::Columns {
            date,
            period,
            measure,
        } => {
            let items = by_period(figures, date, *period, measure)?;
            VisualContent::Columns {
                format: FigureFormat::compact(items.iter().map(|point| point.value)),
                items,
            }
        }
        PlannedContent::Line {
            date,
            period,
            measure,
            even,
        } => {
            let items = by_period(figures, date, *period, measure)?;
            VisualContent::Line {
                even: *even,
                format: FigureFormat::compact(items.iter().map(|point| point.value)),
                items,
            }
        }
        PlannedContent::Slicer(column) => {
            // Without the rows that have no value: the charts leave them out, so
            // choosing them would empty the page.
            let mut values = by_category(figures, column, &Measure::Rows)?
                .into_iter()
                .filter_map(|point| point.label)
                .collect::<Vec<_>>();
            values.sort();
            let more_count = values.len().saturating_sub(PREVIEW_SLICER_VALUES);
            values.truncate(PREVIEW_SLICER_VALUES);
            VisualContent::Slicer { values, more_count }
        }
        PlannedContent::Table(columns) => VisualContent::Table {
            numeric: {
                let schema =
                    figures.plan.clone().collect_schema().map_err(|error| {
                        format!("No se pudo leer la tabla del informe: {error}")
                    })?;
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
            rows: table_rows(figures, columns)?,
        },
    })
}

/// How a number is read, by the words of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NumberKind {
    /// Money: what a summary is usually about.
    Amount,
    /// Money of one person (a salary): as important, but it is averaged.
    Pay,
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
    // «Sales last year» or «times last year» are quantities of a period.
    let of_a_period = is(&[
        "last", "previous", "this", "current", "per", "por", "anterior", "pasado", "actual",
    ]) && (is(&["times", "veces", "count"])
        || starts(&[
            "total",
            "cantidad",
            "unidades",
            "quantity",
            "units",
            "importe",
            "monto",
            "venta",
            "sale",
            "ingreso",
            "income",
            "revenue",
            "gasto",
            "coste",
            "costo",
            "amount",
            "profit",
            "beneficio",
            "salar",
            "sueldo",
        ]));
    // «EmployeeNumber», «InvoiceNo»: at the end, a number names one thing.
    let numbered = names.len() > 1
        && names.last().is_some_and(|name| {
            ["number", "no", "num", "nro", "numero", "número"].contains(&name.as_str())
        });
    let time = is(&[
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
    ]);
    if numbered || (time && !of_a_period) {
        return NumberKind::Label;
    }
    if is(&[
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
    // «Tiempo» alone is a clock, and a district is a place with a number.
    if is(&["district", "distrito", "tract"])
        || matches!(names.as_slice(), [only] if ["time", "tiempo", "hora", "hour"].contains(&only.as_str()))
    {
        return NumberKind::Label;
    }
    // «TotalWorkingYears» is the total of one person: adding people up is not.
    if is(&[
        "years", "años", "age", "edad", "rating", "score", "level", "nivel",
    ]) {
        return NumberKind::Level;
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
    } else if starts(&["salar", "sueldo", "wage", "income"]) {
        NumberKind::Pay
    } else {
        NumberKind::Level
    }
}

/// Whether the name says how much or how good: with few values such a column is
/// still a quantity, not a code.
pub(super) fn says_quantity(column: &str) -> bool {
    number_kind(column) < NumberKind::Level
        || split(column).iter().any(|name| {
            [
                "num",
                "number",
                "count",
                "times",
                "veces",
                "qty",
                "uds",
                "price",
                "precio",
                "rating",
                "score",
                "nota",
                "puntuacion",
                "puntuación",
                "valoracion",
                "valoración",
                "stars",
                "estrellas",
                "level",
                "nivel",
                "satisfaction",
                "satisfaccion",
                "satisfacción",
                "involvement",
                "balance",
                "capacity",
                "capacidad",
                "seats",
                "asientos",
                "rooms",
                "bedrooms",
                "bathrooms",
                "baths",
                "habitaciones",
                "dormitorios",
                "cuartos",
                "baños",
                "banos",
                "children",
                "hijos",
                "dependents",
                "years",
                "años",
                "age",
                "edad",
            ]
            .contains(&name.as_str())
        })
}

/// Whether adding the column up means something: ages, scores, rates and prices
/// of one unit are only averaged.
pub(super) fn can_be_added_up(column: &str) -> bool {
    let names = split(column);
    let is = |list: &[&str]| names.iter().any(|name| list.contains(&name.as_str()));
    if is(&[
        "years",
        "años",
        "age",
        "edad",
        "rating",
        "score",
        "level",
        "nivel",
        "nota",
        "puntuacion",
        "puntuación",
        "valoracion",
        "valoración",
        "satisfaction",
        "satisfaccion",
        "satisfacción",
        "involvement",
    ]) || (is(&["life"]) && is(&["balance"]))
    {
        return false;
    }
    names.iter().any(|name| name.starts_with("total"))
        || !is(&[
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
        ])
}

/// A column whose numbers are years, which are written without separators.
pub(super) fn names_year(column: &str) -> bool {
    split(column)
        .iter()
        .any(|name| ["year", "año", "anio", "ano"].contains(&name.as_str()))
}

/// Months, weekdays, quarters, years and hours read in their own order, not by
/// size: by the name and every value a whole number in its range.
pub(super) fn natural_order<'a>(column: &str, mut values: impl Iterator<Item = &'a str>) -> bool {
    let names = split(column);
    let is = |list: &[&str]| names.iter().any(|name| list.contains(&name.as_str()));
    let last = |list: &[&str]| {
        names
            .last()
            .is_some_and(|name| list.contains(&name.as_str()))
    };
    let range = if is(&["weekday", "dayofweek", "diasemana"])
        || (is(&["dia", "día", "day"]) && is(&["semana", "week"]))
    {
        0..=7
    } else if last(&["month", "mes"]) {
        1..=12
    } else if last(&["quarter", "trimestre"]) {
        1..=4
    } else if last(&["hour", "hora"]) {
        0..=24
    } else if last(&["day", "dia", "día"]) {
        1..=31
    } else if names_year(column) {
        1000..=2999
    } else {
        return false;
    };
    values.all(|value| {
        value
            .parse::<i64>()
            .is_ok_and(|value| range.contains(&value))
    })
}

/// Puts first what most people look for: money, then units, then the rest.
pub(super) fn by_importance(measures: &mut [String]) {
    measures.sort_by_key(|column| number_kind(column));
}

pub(super) fn is_label(column: &str) -> bool {
    number_kind(column) == NumberKind::Label
}

/// The measure Gráficos starts with, chosen like the one of the report: money,
/// then units, then the rest. `None` when no column says a quantity.
pub(super) fn proposed_metric(measures: &[String]) -> Option<ReportMetric> {
    measures
        .iter()
        .filter(|column| number_kind(column) != NumberKind::Label)
        .min_by_key(|column| number_kind(column))
        .map(|column| natural_metric(column))
}

/// The notes of the report under a trend: a last period cut short and the rows
/// without a date.
pub(super) fn trend_notes(
    plan: &LazyFrame,
    metric: &ReportMetric,
    date: &str,
) -> Result<Vec<String>, String> {
    let figures = Figures::of_metric(plan, metric);
    let Some(bounds) = date_bounds(&figures, date)? else {
        return Ok(Vec::new());
    };
    let period = line_period(bounds);
    let measure = Measure::from(metric);
    let mut notes = Vec::new();
    if matches!(measure, Measure::Rows | Measure::Sum(_)) {
        notes.extend(cut_short(&figures, date, period)?);
    }
    if let Some(share) = without_date(&figures, date)? {
        let line = PlannedContent::Line {
            date: date.to_owned(),
            period,
            measure,
            even: false,
        };
        if let ShownNote::Text { text } = (Note::Missing { share }).shown(&line) {
            notes.push(text);
        }
    }
    Ok(notes)
}

/// «nov 2025: -7 % vs oct» for the measure and for the rows of `plan`, with
/// the whole periods and the words of the report.
pub(super) fn metric_changes(
    plan: &LazyFrame,
    metric: &ReportMetric,
    date: &str,
) -> Result<(Option<String>, Option<String>), String> {
    let figures = Figures::of_metric(plan, metric);
    let Some(bounds) = date_bounds(&figures, date)? else {
        return Ok((None, None));
    };
    let Some(change) = last_change(&figures, date, line_period(bounds))? else {
        return Ok((None, None));
    };
    Ok((
        change.text(&figures, &Measure::from(metric))?,
        change.text(&figures, &Measure::Rows)?,
    ))
}

pub(super) fn natural_metric(column: &str) -> ReportMetric {
    let column = column.to_owned();
    if matches!(number_kind(&column), NumberKind::Amount | NumberKind::Count) {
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
    measures.retain(|column| !is_label(column));
    by_importance(&mut measures);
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
    let figures = Figures::new(&plan, &design);
    let (planned, unavailable) = match plan_visuals(&figures, &design)? {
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
    let checks = if unavailable.is_none() {
        let measured = std::iter::once(&design.metric)
            .chain(&design.other_metrics)
            .cloned()
            .collect::<Vec<_>>();
        super::data_checks::data_checks(&plan, profile, &measured, &design.categories)?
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
                notes: visual
                    .notes
                    .iter()
                    .map(|note| note.shown(&visual.content))
                    .collect(),
                x: visual.x,
                y: visual.y,
                width: visual.width,
                height: visual.height,
                column: visual.column().cloned(),
                edits: visual.edits(&design.metric),
                content: preview_content(&figures, &visual)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(ReportPreview {
        checks,
        left_out,
        design,
        width: PAGE_WIDTH,
        height: PAGE_HEIGHT,
        visuals,
        unavailable,
        locale: system_locale(),
        options: ReportOptions {
            measures: offered.measures,
            metrics: offered.metrics,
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
    /// The second line of a visual, by its place on the page.
    notes: Vec<(usize, String)>,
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
            notes: Vec::new(),
            row_number: None,
        };
        for (index, visual) in visuals.iter().enumerate() {
            match &visual.content {
                PlannedContent::Card {
                    measure, change, ..
                } => {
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
                    ..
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
                PlannedContent::Breakdown { column, measures } => {
                    model.add_measure(&mut names, &Measure::Portion(column.clone()));
                    for measure in measures {
                        model.add_measure(&mut names, measure);
                    }
                }
                PlannedContent::Table(_) => model.row_number = Some(names.claim("N.º de fila")),
                PlannedContent::Slicer(_) | PlannedContent::Header { .. } => {}
            }
            if !visual.notes.is_empty() {
                let name = names.claim(&format!("Nota de {}", visual.title()));
                model.notes.push((index, name));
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

    fn note_name(&self, index: usize) -> Option<&str> {
        self.notes
            .iter()
            .find(|(known, _)| *known == index)
            .map(|(_, name)| name.as_str())
    }

    /// The column of the model whose values a chart draws or a filter offers.
    fn drawn_column(&self, content: &PlannedContent) -> Result<Option<&str>, String> {
        Ok(match content {
            PlannedContent::Bars { column, .. }
            | PlannedContent::Share { column, .. }
            | PlannedContent::Breakdown { column, .. }
            | PlannedContent::Slicer(column) => Some(self.column(column)?.name.as_str()),
            PlannedContent::Line { date, period, .. }
            | PlannedContent::Columns { date, period, .. } => Some(self.period_name(date, *period)),
            _ => None,
        })
    }

    /// The second line of a visual as DAX: what the preview writes, worked out
    /// again whenever the page is filtered.
    fn note_dax(&self, visual: &PlannedVisual, locale: &str) -> Result<String, String> {
        let number = |value: &str, decimals: u8| {
            let format = if decimals == 0 { "#,0" } else { "#,0.00" };
            format!("FORMAT({value}, \"{format}\", \"{locale}\")")
        };
        let text = |value: &str| format!("\"{}\"", value.replace('"', "\"\""));
        let drawn = self
            .drawn_column(&visual.content)?
            .map(dax_column)
            .unwrap_or_default();
        let mut parts = visual
            .subtitle()
            .map(|subtitle| text(&subtitle))
            .into_iter()
            .collect::<Vec<_>>();
        for note in &visual.notes {
            parts.push(match note {
                Note::Range { column, from, to } => {
                    let column = dax_column(&self.column(column)?.name);
                    let decimals = range_decimals(*from, *to);
                    format!(
                        "IF(NOT ISBLANK(MIN({column})), \"De \" & {} & \" a \" & {})",
                        number(&format!("MIN({column})"), decimals),
                        number(&format!("MAX({column})"), decimals),
                    )
                }
                Note::Even { from, to } => {
                    let measure = match &visual.content {
                        PlannedContent::Bars { measure, .. }
                        | PlannedContent::Columns { measure, .. }
                        | PlannedContent::Line { measure, .. } => self.measure_name(measure),
                        _ => return Err("No se pudo preparar el informe.".to_owned()),
                    };
                    let measure = format!("[{}]", measure.replace(']', "]]"));
                    let values = format!("FILTER(VALUES({drawn}), NOT ISBLANK({drawn}))");
                    let decimals = FigureFormat::full([*from, *to].into_iter()).decimals;
                    format!(
                        "(VAR Menor = MINX({values}, {measure}) VAR Mayor = MAXX({values}, {measure}) RETURN IF(NOT ISBLANK(Mayor), IF(Mayor - Menor <= {EVEN} * MAX(ABS(Menor), ABS(Mayor)), {}, \"De \") & {} & \" a \" & {}))",
                        text(&format!("{} ", visual.content.even_words())),
                        number("Menor", decimals),
                        number("Mayor", decimals),
                    )
                }
                Note::CutShort(words) => text(words),
                Note::Missing { .. } => format!(
                    "(VAR Vacias = CALCULATE(COUNTROWS({TABLE}), FILTER(ALL({drawn}), ISBLANK({drawn}))) VAR Parte = DIVIDE(Vacias, CALCULATE(COUNTROWS({TABLE}), REMOVEFILTERS({drawn})), 0) RETURN {} & IF(Parte > 0 && Parte < 0.005, \"menos del 1 %\", (ROUND(Parte * 100, 0) + 0) & \" %\") & \" de las filas\")",
                    text(&format!("{} ", visual.content.missing_words())),
                ),
            });
        }
        Ok(parts.join(" & \" · \" & "))
    }

    /// The table of the model: measures, columns and the query over the Parquet file.
    fn table(&self, visuals: &[PlannedVisual], parquet: &str) -> Result<ModelTable, String> {
        let mut measures = Vec::new();
        let mut columns = Vec::new();
        for (measure, name) in &self.measures {
            let (expression, format) = match measure {
                Measure::Rows => (format!("COUNTROWS({TABLE})"), "#,0"),
                Measure::Distinct(column) => (
                    format!("DISTINCTCOUNT({})", dax_column(&self.column(column)?.name)),
                    "#,0",
                ),
                Measure::Portion(column) => (
                    format!(
                        "DIVIDE(COUNTROWS({TABLE}), CALCULATE(COUNTROWS({TABLE}), ALLSELECTED({})))",
                        dax_column(&self.column(column)?.name)
                    ),
                    "0 %",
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
            measures.push(TableMeasure {
                name: name.clone(),
                expression,
                format: Some(format),
            });
        }
        for (measure, change, name) in &self.changes {
            let column = self.column(&change.date)?;
            if column.tmdl_type != "dateTime" {
                return Err(format!(
                    "La columna '{}' no es una fecha en la copia exportada.",
                    change.date
                ));
            }
            measures.push(TableMeasure {
                name: name.clone(),
                expression: change.dax(self.measure_name(measure), &dax_column(&column.name)),
                format: None,
            });
        }
        let locale = system_locale();
        for (index, name) in &self.notes {
            measures.push(TableMeasure {
                name: name.clone(),
                expression: self.note_dax(&visuals[*index], &locale)?,
                format: None,
            });
        }
        if let Some(name) = &self.row_number {
            columns.push(TableColumn {
                name: name.clone(),
                data_type: "int64",
                format: Some("0"),
            });
        }
        columns.extend(self.columns.iter().map(|column| TableColumn {
            name: column.name.clone(),
            data_type: column.tmdl_type,
            format: column.format,
        }));
        for (date, period, name) in &self.periods {
            let column = self.column(date)?;
            if column.tmdl_type != "dateTime" {
                return Err(format!(
                    "La columna '{date}' no es una fecha en la copia exportada."
                ));
            }
            let (_, data_type, format) = self.period_type(*period);
            columns.push(TableColumn {
                name: name.clone(),
                data_type,
                format,
            });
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
        let mut last = "Tipos".to_owned();
        // Periods are read with the data. As calculated columns Power BI would
        // open the project asking to refresh them by hand.
        for (index, (date, period, name)) in self.periods.iter().enumerate() {
            let step = format!("Periodo{}", index + 1);
            steps.push(format!(
                "{step} = Table.AddColumn({last}, {}, each let d = Date.From([#{}]) in if d = null then null else {}, {})",
                m_text(name),
                m_text(&self.column(date)?.name),
                self.period_formula(*period),
                self.period_type(*period).0,
            ));
            last = step;
        }
        if let Some(name) = &self.row_number {
            steps.push(format!(
                "Numeradas = Table.AddIndexColumn({last}, {}, 1, 1, Int64.Type)",
                m_text(name)
            ));
            last = "Numeradas".to_owned();
        }
        Ok(ModelTable {
            measures,
            columns,
            query: format!("let\n    {}\nin\n    {last}", steps.join(",\n    ")),
        })
    }

    /// Power Query type, TMDL type and format of a period column.
    fn period_type(&self, period: Period) -> (&'static str, &'static str, Option<&'static str>) {
        match period {
            Period::Day => ("type date", "dateTime", Some("Short Date")),
            Period::Month if self.uses_month_axis() => ("type date", "dateTime", Some("mmm yyyy")),
            Period::Month | Period::Quarter => ("type text", "string", None),
            Period::Year => ("Int64.Type", "int64", Some("0")),
        }
    }

    /// The period of the day `d` in Power Query.
    fn period_formula(&self, period: Period) -> &'static str {
        match period {
            Period::Day => "d",
            Period::Month if self.uses_month_axis() => "Date.StartOfMonth(d)",
            Period::Month => {
                "Text.From(Date.Year(d)) & \"-\" & Text.PadStart(Text.From(Date.Month(d)), 2, \"0\")"
            }
            Period::Quarter => {
                "Text.From(Date.Year(d)) & \" T\" & Text.From(Date.QuarterOfYear(d))"
            }
            Period::Year => "Date.Year(d)",
        }
    }

    /// Months are dates on a line and text on columns; a page never has both.
    fn uses_month_axis(&self) -> bool {
        !self
            .periods
            .iter()
            .any(|(_, period, _)| *period == Period::Day)
    }
}

/// The table as both files describe it: TMDL in the project and TMSL (JSON) in
/// the template.
struct ModelTable {
    measures: Vec<TableMeasure>,
    columns: Vec<TableColumn>,
    /// The Power Query that loads it.
    query: String,
}

struct TableMeasure {
    name: String,
    expression: String,
    format: Option<&'static str>,
}

struct TableColumn {
    name: String,
    data_type: &'static str,
    format: Option<&'static str>,
}

const MODEL_CULTURE: &str = "es-ES";
const COMPATIBILITY_LEVEL: u32 = 1600;

impl ModelTable {
    fn tmdl(&self) -> String {
        let mut text = format!("table {TABLE}\n\n");
        for measure in &self.measures {
            let _ = writeln!(
                text,
                "\tmeasure {} = {}",
                tmdl_name(&measure.name),
                measure.expression
            );
            if let Some(format) = measure.format {
                let _ = writeln!(text, "\t\tformatString: {format}");
            }
            text.push('\n');
        }
        for column in &self.columns {
            let _ = write!(
                text,
                "\tcolumn {}\n\t\tdataType: {}\n",
                tmdl_name(&column.name),
                column.data_type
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
        let _ = writeln!(
            text,
            "\tpartition {TABLE} = m\n\t\tmode: import\n\t\tsource =\n\t\t\t\t{}",
            self.query.replace('\n', "\n\t\t\t\t")
        );
        text
    }

    /// The whole model as the template holds it.
    fn tmsl(&self, id: &str) -> serde_json::Value {
        use serde_json::json;
        let with_format = |mut value: serde_json::Value, format: Option<&str>| {
            if let Some(format) = format {
                value["formatString"] = json!(format);
            }
            value
        };
        json!({
            "name": id,
            "compatibilityLevel": COMPATIBILITY_LEVEL,
            "model": {
                "culture": MODEL_CULTURE,
                "defaultPowerBIDataSourceVersion": "powerBI_V3",
                "sourceQueryCulture": MODEL_CULTURE,
                "tables": [{
                    "name": TABLE,
                    "columns": self.columns.iter().map(|column| with_format(json!({
                        "name": column.name,
                        "dataType": column.data_type,
                        "sourceColumn": column.name,
                        "summarizeBy": "none",
                    }), column.format)).collect::<Vec<_>>(),
                    "measures": self.measures.iter().map(|measure| with_format(json!({
                        "name": measure.name,
                        "expression": measure.expression,
                    }), measure.format)).collect::<Vec<_>>(),
                    "partitions": [{
                        "name": TABLE,
                        "mode": "import",
                        "source": { "type": "m", "expression": self.query.lines().collect::<Vec<_>>() },
                    }],
                }],
                "annotations": [{ "name": "__PBI_TimeIntelligenceEnabled", "value": "0" }],
            },
        })
    }
}

/// The region of Windows («es-DO»): Power BI writes its figures with it, so the
/// preview and the notes do too.
fn system_locale() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultLocaleName(name: *mut u16, length: i32) -> i32;
        }
        let mut name = [0_u16; 85];
        // SAFETY: the buffer is as long as it says (LOCALE_NAME_MAX_LENGTH).
        let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        // The length counts the closing zero.
        if let Ok(length) = usize::try_from(length - 1) {
            let name = String::from_utf16_lossy(&name[..length]);
            // Without «es-ES_tradnl» and the like, which only Windows knows.
            if !name.is_empty()
                && name
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
            {
                return name;
            }
        }
    }
    MODEL_CULTURE.to_owned()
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

const TITLE_FONT: &str = "Segoe UI Semibold";
const TEXT_FONT: &str = "Segoe UI";
const THEME_FILE: &str = "Columnia.json";
const FABRIC_SCHEMAS: &str = "https://developer.microsoft.com/json-schemas/fabric/";

fn report_schema(name: &str) -> String {
    format!("{FABRIC_SCHEMAS}item/report/definition/{name}/schema.json")
}

/// The card every visual sits on: its name, how it is calculated and its shadow.
fn container(
    index: usize,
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
    let card = matches!(visual.content, PlannedContent::Card { .. });
    let low_card = visual.single_title && card;
    // The figure the page is about stands on its colour.
    let main = matches!(visual.content, PlannedContent::Card { main: true, .. });
    let ink = if main { CARD_COLOR } else { INK };
    let ink_soft = if main { CARD_COLOR } else { INK_SOFT };
    let mut container = json!({
        "title": [{ "properties": {
            "show": shown(true),
            "text": text_literal(&visual.title()),
            // A second line would push the figure out of a low card.
            "titleWrap": shown(false),
            "fontColor": solid(ink),
            "fontFamily": text_literal(TITLE_FONT),
            "fontSize": literal(if low_card { "11D" } else { "12D" }),
        } }],
        "background": [{ "properties": {
            "show": shown(true),
            "color": solid(if main { colors.high } else { CARD_COLOR }),
            "transparency": literal("0D"),
        } }],
        // The edge only gives the round corners: it has the colour of the card.
        "border": [{ "properties": {
            "show": shown(true),
            "color": solid(if main { colors.high } else { CARD_COLOR }),
            "radius": literal("14D"),
        } }],
        "dropShadow": [{ "properties": {
            "show": shown(true),
            "preset": text_literal("Custom"),
            "position": text_literal("Outer"),
            "color": solid(INK),
            "angle": literal("90L"),
            "shadowDistance": literal("3L"),
            "shadowBlur": literal("12L"),
            "shadowSpread": literal("0L"),
            "transparency": literal("88L"),
        } }],
        "padding": [{ "properties": {
            "top": literal("10D"), "bottom": literal("10D"), "left": literal("14D"), "right": literal("14D"),
        } }],
    });
    // The second line is a measure when it holds figures: it changes with the filters.
    let measure = match &visual.content {
        PlannedContent::Card { measure, .. } => model.change_name(measure),
        _ => None,
    };
    let text = match (
        measure.or_else(|| model.note_name(index)),
        visual.subtitle(),
    ) {
        (Some(name), _) => json!({ "expr": { "Measure": {
            "Expression": { "SourceRef": { "Entity": TABLE } }, "Property": name,
        } } }),
        (None, Some(subtitle)) => text_literal(&subtitle),
        (None, None) => return container,
    };
    container["subTitle"] = json!([{ "properties": {
        "show": shown(true),
        "text": text,
        "titleWrap": shown(false),
        "fontColor": solid(ink_soft),
        "fontFamily": text_literal(TEXT_FONT),
        "fontSize": literal("10D"),
    } }]);
    container
}

/// Figures written the way the preview does.
fn figure_properties(format: FigureFormat) -> serde_json::Value {
    serde_json::json!({
        "labelDisplayUnits": literal(&format!("{}D", format.unit)),
        "labelPrecision": literal(&format!("{}L", format.decimals)),
    })
}

/// Letters of a figure, with one separator every three digits and the sign.
fn figure_length(value: f64, format: FigureFormat) -> usize {
    let digits = format!("{:.*}", usize::from(format.decimals), value.abs());
    let whole = digits.find('.').unwrap_or(digits.len());
    digits.len() + whole.saturating_sub(1) / 3 + 1
}

/// Points of a key figure: a long one gets smaller so that all of it fits.
fn card_font_size(value: Option<f64>, format: FigureFormat, compared: bool) -> usize {
    let length = value.map_or(1, |value| figure_length(value, format));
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
        (PlannedContent::Card { measure, main, .. }, VisualContent::Card { value, format, .. }) => {
            let default = |properties: serde_json::Value| json!([{ "properties": properties, "selector": { "id": "default" } }]);
            let mut figure = figure_properties(*format);
            figure["fontColor"] = solid(if *main { CARD_COLOR } else { colors.high });
            figure["fontFamily"] = text_literal(TITLE_FONT);
            figure["fontSize"] = literal(&format!(
                "{}D",
                card_font_size(*value, *format, visual.height > 100)
            ));
            figure["horizontalAlignment"] = text_literal("left");
            json!({
                "visualType": "cardVisual",
                "query": { "queryState": { "Data": {
                    "projections": [projection("Measure", model.measure_name(measure))]
                } } },
                "objects": {
                    "value": default(figure),
                    // The name is already in the title.
                    "label": default(json!({ "show": off() })),
                    "outline": default(json!({ "show": off() })),
                    "fillCustom": default(json!({
                        "show": on(),
                        "fillColor": solid(if *main { colors.high } else { CARD_COLOR }),
                        "transparency": literal("0D"),
                    })),
                    "padding": default(json!({
                        "paddingSelection": text_literal("Custom"),
                        "leftMargin": literal("0L"), "rightMargin": literal("0L"),
                        "topMargin": literal("0L"), "bottomMargin": literal("0L"),
                    })),
                },
            })
        }
        (
            PlannedContent::Bars {
                column,
                measure,
                even,
                natural,
            },
            VisualContent::Bars { format, .. },
        ) => {
            let name = model.measure_name(measure);
            // Each bar from light to dark with its own value.
            let scale = json!([{
                "properties": { "fill": { "solid": { "color": { "expr": { "FillRule": {
                    "Input": field("Measure", name),
                    "FillRule": { "linearGradient2": {
                        "min": { "color": text_literal(colors.low)["expr"] },
                        "max": { "color": text_literal(colors.high)["expr"] },
                        "nullColoringStrategy": { "strategy": text_literal("asZero")["expr"] },
                    } },
                } } } } } },
                "selector": { "data": [{ "dataViewWildcard": { "matchingOption": 1 } }] },
            }]);
            let one_color = json!([{ "properties": { "defaultColor": solid(colors.main) } }]);
            let category = &model.column(column)?.name;
            chart(
                "clusteredBarChart",
                category,
                measure,
                if *natural {
                    sorted("Column", category, "Ascending")
                } else {
                    sorted("Measure", name, "Descending")
                },
                json!({
                    "categoryAxis": categorical(),
                    "valueAxis": hidden_axis(),
                    // Inside a dark bar the figure could not be read.
                    "labels": outside(figures(*format)),
                    // The figures are on the bars: no key for the colour scale.
                    "legend": [{ "properties": { "show": off() } }],
                    "dataPoint": if *even { one_color } else { scale },
                }),
            )
        }
        (
            PlannedContent::Breakdown { column, measures },
            VisualContent::Breakdown { rows, formats, .. },
        ) => {
            let portion = Measure::Portion(column.clone());
            let share = model.measure_name(&portion);
            let headed = |mut value: serde_json::Value, heading: &str| {
                value["displayName"] = json!(heading);
                // With one field marked, a table hides every measure.
                if let Some(fields) = value.as_object_mut() {
                    fields.remove("active");
                }
                value
            };
            let mut projections = vec![headed(
                projection("Column", &model.column(column)?.name),
                &sentence_case(column),
            )];
            projections.extend(std::iter::once(&portion).chain(measures).map(|measure| {
                headed(
                    projection("Measure", model.measure_name(measure)),
                    &measure.heading(),
                )
            }));
            let mut objects = table_objects(colors);
            // Few rows breathe; many have to fit.
            objects["grid"][0]["properties"]["rowPadding"] = literal(match rows.len() {
                ..=3 => "7D",
                4 => "4D",
                _ => "1D",
            });
            // Every column fits in the card: the values take what is left.
            let widths = std::iter::once(44)
                .chain(formats.iter().zip(measures).enumerate().map(
                    |(index, (format, measure))| {
                        let longest = rows
                            .iter()
                            .filter_map(|row| row.values.get(index).copied().flatten())
                            .map(|value| figure_length(value, *format))
                            .max()
                            .unwrap_or(0);
                        let heading = measure.heading();
                        let word = heading.split(' ').map(|word| word.chars().count()).max();
                        // A cut word of the heading would wrap by letters.
                        (longest * 7 + 12).max(word.unwrap_or(0) * 6 + 18) as u32
                    },
                ))
                .collect::<Vec<_>>();
            let left = (visual.width - 36)
                .saturating_sub(widths.iter().sum())
                .max(72);
            objects["columnWidth"] = std::iter::once(left)
                .chain(widths)
                .zip(&projections)
                .map(|(width, column)| {
                    json!({
                        "properties": { "value": literal(&format!("{width}D")) },
                        "selector": { "metadata": column["queryRef"] },
                    })
                })
                .collect();
            let headers = &mut objects["columnHeaders"][0]["properties"];
            headers["autoSizeColumnWidth"] = off();
            headers["columnAdjustment"] = text_literal("none");
            for (part, size) in [("columnHeaders", "8D"), ("values", "9D")] {
                objects[part][0]["properties"]["fontSize"] = literal(size);
            }
            // Behind the figure, a bar as long as the part it is.
            objects["columnFormatting"] = json!([{
                "properties": { "dataBars": {
                    "positiveColor": solid(colors.edge),
                    "negativeColor": solid(colors.edge),
                    "axisColor": solid(CARD_COLOR),
                    "reverseDirection": off(),
                    "hideText": off(),
                } },
                "selector": { "metadata": format!("{TABLE}.{share}") },
            }]);
            json!({
                "visualType": "tableEx",
                "query": {
                    "queryState": { "Values": { "projections": projections } },
                    "sortDefinition": sorted("Measure", share, "Descending"),
                },
                "objects": objects,
            })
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
                even,
            },
            VisualContent::Line { items, format, .. },
        ) => {
            let name = model.period_name(date, *period);
            let (top, whole) = axis_top(items);
            let scale = FigureFormat {
                decimals: if whole && format.unit == 1 {
                    0
                } else {
                    format.decimals
                },
                ..*format
            };
            let mut values = value_axis(scale, zero_edge(items));
            // Cut to its range, a level line would run along the edge of the card.
            if *even && top > 0.0 {
                values[0]["properties"]["end"] = literal(&format!("{top}D"));
            }
            chart(
                if *even { "lineChart" } else { "areaChart" },
                name,
                measure,
                sorted("Column", name, "Ascending"),
                json!({
                    "categoryAxis": axis_text(json!({ "gridlineShow": off() })),
                    "valueAxis": values,
                    "dataPoint": [{ "properties": { "defaultColor": solid(colors.main) } }],
                    "lineStyles": [{ "properties": {
                        "strokeWidth": literal("3L"),
                        "showMarker": if *even { on() } else { off() },
                        "markerSize": literal("7D"),
                    } }],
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
                "objects": table_objects(colors),
            })
        }
        _ => return Err("No se pudo preparar el informe.".to_owned()),
    };
    body["visualContainerObjects"] = container(index, visual, model, colors);
    body["drillFilterOtherVisuals"] = json!(true);
    let mut document = json!({
        "$schema": report_schema("visualContainer/2.0.0"),
        "name": visual_id(index),
        "position": {
            "x": visual.x, "y": visual.y, "z": index * 1000,
            "width": visual.width, "height": visual.height, "tabOrder": index * 1000,
        },
        "visual": body,
    });
    // Rows without the value are no category: the second line counts them.
    if let Some(column) = model.drawn_column(&visual.content)? {
        document["filterConfig"] = json!({ "filters": [{
            "name": format!("conValor{:02}", index + 1),
            "field": field("Column", column),
            "type": "Advanced",
            "filter": {
                "Version": 2,
                "From": [{ "Name": "d", "Entity": TABLE, "Type": 0 }],
                "Where": [{ "Condition": { "Not": { "Expression": { "Comparison": {
                    "ComparisonKind": 0,
                    "Left": { "Column": {
                        "Expression": { "SourceRef": { "Source": "d" } }, "Property": column,
                    } },
                    "Right": { "Literal": { "Value": "null" } },
                } } } } }],
            },
            "howCreated": "User",
        }] });
    }
    Ok(document)
}

fn table_objects(colors: &ReportPaletteColors) -> serde_json::Value {
    use serde_json::json;
    let on = || literal("true");
    let off = || literal("false");
    json!({
        "grid": [{ "properties": {
            "gridVertical": off(), "gridHorizontal": on(),
            "gridHorizontalColor": solid(GRID), "rowPadding": literal("4D"),
        } }],
        "columnHeaders": [{ "properties": {
            "backColor": solid(colors.desk), "fontColor": solid(INK), "bold": on(),
            "wordWrap": on(),
            // The columns share the whole width, as in the preview.
            "columnAdjustment": text_literal("growToFit"),
        } }],
        "values": [{ "properties": {
            "backColorPrimary": solid(CARD_COLOR), "backColorSecondary": solid("#f7faf9"),
            "fontColorPrimary": solid(INK), "fontColorSecondary": solid(INK),
        } }],
        "total": [{ "properties": { "totals": off() } }],
    })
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

/// The top of the scale the preview draws (`axisTicks`), and whether its steps
/// are whole enough to be written without decimals.
fn axis_top(items: &[ReportPoint]) -> (f64, bool) {
    let top = items
        .iter()
        .fold(0.0_f64, |top, point| top.max(point.value));
    let bottom = items
        .iter()
        .fold(0.0_f64, |low, point| low.min(point.value));
    let rough = match (top - bottom) / 4.0 {
        rough if rough > 0.0 => rough,
        _ => 1.0,
    };
    let power = 10_f64.powf(rough.log10().floor());
    let size = [1.0, 2.0, 2.5, 5.0]
        .into_iter()
        .find(|size| size * power >= rough)
        .unwrap_or(10.0);
    let step = size * power;
    (
        (top / step).ceil() * step,
        step >= 5.0 && step.fract() == 0.0,
    )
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

/// A path relative to the folder of the project, and its text.
type ProjectFile = (String, String);

/// Every file of the project, and the template that holds the same report.
fn project_files(
    design: &ReportDesign,
    parquet: &Path,
    name: &str,
) -> Result<(Vec<ProjectFile>, Vec<u8>), String> {
    use serde_json::json;
    let mut plan = parquet_scan(parquet)?;
    let schema = plan
        .collect_schema()
        .map_err(|error| format!("No se pudo leer la copia exportada: {error}"))?;
    validate_report_design(design)?;
    for column in design.shown_columns(true, false) {
        if !schema.contains(column) {
            return Err(format!(
                "La columna '{column}' no está en la copia exportada. Vuelve a diseñar el informe."
            ));
        }
    }
    let figures = Figures::new(&plan, design);
    let visuals = plan_visuals(&figures, design)??;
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
            "textClasses": {
                "label": { "fontFace": TEXT_FONT }, "title": { "fontFace": TITLE_FONT },
                "callout": { "fontFace": TITLE_FONT }, "header": { "fontFace": TITLE_FONT },
            },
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
        let shown = preview_content(&figures, visual)?;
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
        format!("database\n\tcompatibilityLevel: {COMPATIBILITY_LEVEL}\n"),
    ));
    files.push((
        format!("{definition}/model.tmdl"),
        format!(
            "model Model\n\tculture: {MODEL_CULTURE}\n\tdefaultPowerBIDataSourceVersion: powerBI_V3\n\tsourceQueryCulture: {MODEL_CULTURE}\n\nannotation __PBI_TimeIntelligenceEnabled = 0\n\nref table {TABLE}\n"
        ),
    ));
    let table = model.table(&visuals, &windows_path(parquet))?;
    files.push((format!("{definition}/tables/{TABLE}.tmdl"), table.tmdl()));
    let template = template_file(&table.tmsl(&random_uuid()?), &files)
        .map_err(|error| format!("No se pudo preparar el informe: {error}"))?;
    Ok((files, template))
}

/// The same report as a Power BI template (`.pbit`). A project opens without
/// data and asks to refresh; a template loads them on its own. Microsoft does
/// not document its parts, so the project always goes beside it.
fn template_file(
    model: &serde_json::Value,
    project: &[ProjectFile],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use serde_json::json;
    use std::io::Write as _;
    const CONTENT_TYPES: &str = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"json\" ContentType=\"\" /><Override PartName=\"/Version\" ContentType=\"\" /><Override PartName=\"/DataModelSchema\" ContentType=\"\" /><Override PartName=\"/DiagramLayout\" ContentType=\"\" /><Override PartName=\"/Settings\" ContentType=\"application/json\" /><Override PartName=\"/Metadata\" ContentType=\"application/json\" /></Types>";
    let wide = |text: String| {
        text.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    };
    let diagram = "Todas las tablas";
    let mut parts = vec![
        // The version of a package whose report is in the PBIR format.
        ("Version".to_owned(), wide("1.32".to_owned())),
        ("[Content_Types].xml".to_owned(), CONTENT_TYPES.into()),
        (
            "DataModelSchema".to_owned(),
            wide(serde_json::to_string_pretty(model)?),
        ),
        (
            "DiagramLayout".to_owned(),
            wide(
                json!({
                    "version": "1.1.0",
                    "diagrams": [{
                        "ordinal": 0, "scrollPosition": { "x": 0, "y": 0 }, "nodes": [],
                        "name": diagram, "zoomValue": 100, "pinKeyFieldsToTop": false,
                        "showExtraHeaderInfo": false, "hideKeyFieldsWhenCollapsed": false,
                        "tablesLocked": false,
                    }],
                    "selectedDiagram": diagram,
                    "defaultDiagram": diagram,
                })
                .to_string(),
            ),
        ),
        (
            "Settings".to_owned(),
            wide(
                json!({
                    "Version": 4,
                    "ReportSettings": {},
                    "QueriesSettings": {
                        "TypeDetectionEnabled": true, "RelationshipImportEnabled": true,
                        "Version": "2.130.0.0",
                    },
                })
                .to_string(),
            ),
        ),
        (
            "Metadata".to_owned(),
            wide(json!({ "Version": 5, "AutoCreatedRelationships": [] }).to_string()),
        ),
    ];
    parts.extend(project.iter().filter_map(|(path, text)| {
        let part = path.strip_prefix("Informe.Report/")?;
        (part.starts_with("StaticResources/") || part.starts_with("definition/"))
            .then(|| (format!("Report/{part}"), text.clone().into_bytes()))
    }));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut archive = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        archive.start_file(name, options)?;
        archive.write_all(&bytes)?;
    }
    Ok(archive.finish()?.into_inner())
}

/// Writes the project in a new folder beside the export, with its template, and
/// returns its `.pbip`. A folder the person already has is never touched.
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
    let (files, template) = project_files(design, &export, &name)?;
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
        fs::write(
            folder.join(format!("{name}.{TEMPLATE_EXTENSION}")),
            &template,
        )
    };
    if let Err(error) = write() {
        // Created just above, so nothing of the person's is inside.
        let _ = fs::remove_dir_all(&folder);
        return Err(format!("No se pudo guardar el informe: {error}"));
    }
    Ok(folder.join(format!("{name}.pbip")))
}

const TEMPLATE_EXTENSION: &str = "pbit";

/// The file to open: the template, which loads its data on its own.
pub(super) fn report_template(project: &Path) -> PathBuf {
    project.with_extension(TEMPLATE_EXTENSION)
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
