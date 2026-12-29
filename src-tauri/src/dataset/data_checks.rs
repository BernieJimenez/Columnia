//! What in the data can make a figure of Gráficos or the Power BI report
//! mislead: a handful of impossible values, zeros that mean «sin dato», a
//! total repeated on every line of its order. The sums are right; these say
//! whether what is summed is. Every check reads all the rows and only speaks
//! when it changes the figure that is shown.

use super::power_bi_report::ReportMetric;
use super::*;

/// A value this many times over the 99th percentile is not of the same kind.
const EXTREME_FACTOR: f64 = 5.0;
/// More than one row in a thousand is a long tail, not a mistake.
const MAX_EXTREME_SHARE: f64 = 0.001;
/// The part of the figure a check must change to be worth reading.
const MIN_EFFECT: f64 = 0.005;
const MIN_NUMBERS: usize = 50;
/// Fewer zeros than this are an ordinary value.
const MIN_ZERO_SHARE: f64 = 0.2;
/// Numbers files write for «sin dato»; they count only at an end of the column.
const CODES: [f64; 8] = [
    999.0, 9999.0, 99999.0, 999999.0, -999.0, -9999.0, -99999.0, -999999.0,
];
const MIN_CODE_ROWS: usize = 3;
/// Comparing a key with an amount groups every row.
const MAX_KEY_ROWS: usize = 5_000_000;
const MAX_KEYS: usize = 3;
const MIN_KEY_VALUES: usize = 20;
/// The average of fewer rows is chance: one Ferrari is not what cars cost.
const FEW_ROWS: usize = 10;
/// How far over the whole average the first bar must stand to mislead.
const LEAD: f64 = 1.5;
const MAX_FEW: usize = 2;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCheck {
    /// "extremes", "codes", "zeros", "negatives", "repeated",
    /// "few" or "duplicates".
    pub(super) kind: String,
    pub(super) column: Option<String>,
    /// The rows it speaks of.
    pub(super) count: usize,
    /// Whether the figure is an average; else a sum.
    pub(super) average: bool,
    /// The largest of the extremes, the code, or what the negatives add up to.
    pub(super) value: Option<f64>,
    /// Almost every value stays under this one.
    pub(super) usual: Option<f64>,
    /// The figure as shown and without those rows.
    pub(super) figure: Option<f64>,
    pub(super) without: Option<f64>,
    /// "repeated": the column whose rows carry the same amount. "few": the
    /// value of `column` whose average comes from few rows.
    pub(super) key: Option<String>,
}

fn failed(error: PolarsError) -> String {
    format!("No se pudieron revisar los datos: {error}")
}

fn number(column: &str) -> Expr {
    let number = col(column).cast(DataType::Float64);
    number.clone().filter(number.is_finite())
}

/// One row of figures by name.
struct Row(DataFrame);

impl Row {
    fn of(plan: &LazyFrame, expressions: Vec<Expr>) -> Result<Self, String> {
        plan.clone()
            .select(expressions)
            .collect()
            .map(Self)
            .map_err(failed)
    }

    fn get(&self, name: &str) -> f64 {
        self.0
            .column(name)
            .ok()
            .and_then(|column| column.get(0).ok()?.extract::<f64>())
            .unwrap_or(0.0)
    }

    fn count(&self, name: &str) -> usize {
        self.get(name) as usize
    }
}

fn changes(figure: f64, without: f64) -> bool {
    (figure - without).abs() >= MIN_EFFECT * figure.abs().max(f64::MIN_POSITIVE)
}

/// The checks of `metrics`, the most telling first, and the repeated rows.
pub(super) fn data_checks(
    plan: &LazyFrame,
    profile: &DatasetProfile,
    metrics: &[ReportMetric],
    categories: &[String],
) -> Result<Vec<DataCheck>, String> {
    let mut checks = Vec::new();
    for metric in metrics {
        let Some(column) = metric.column() else {
            continue;
        };
        let average = matches!(metric, ReportMetric::Average { .. });
        if !average {
            checks.extend(repeated_amount(plan, profile, column)?);
        }
        checks.extend(column_checks(plan, column, average)?);
    }
    if let Some(ReportMetric::Average { column }) = metrics.first() {
        let mut few = 0;
        for category in categories {
            if few == MAX_FEW {
                break;
            }
            let found = average_of_few(plan, category, column)?;
            few += usize::from(found.is_some());
            checks.extend(found);
        }
    }
    if profile.duplicate_row_count > 0 {
        checks.push(DataCheck {
            kind: "duplicates".to_owned(),
            column: None,
            count: profile.duplicate_row_count,
            average: false,
            value: None,
            usual: None,
            figure: None,
            without: None,
            key: None,
        });
    }
    Ok(checks)
}

/// The first bar of an average, when it stands out thanks to a few rows.
fn average_of_few(
    plan: &LazyFrame,
    category: &str,
    column: &str,
) -> Result<Option<DataCheck>, String> {
    let whole = Row::of(
        plan,
        vec![
            number(column).mean().alias("mean"),
            number(column).count().alias("numbers"),
        ],
    )?;
    let groups = plan
        .clone()
        .filter(col(category).is_not_null())
        .group_by([col(category).cast(DataType::String).alias("value")])
        .agg([
            number(column).mean().alias("mean"),
            number(column)
                .count()
                .cast(DataType::UInt64)
                .alias("numbers"),
        ])
        .filter(col("numbers").gt(lit(0)))
        .sort(
            ["mean"],
            SortMultipleOptions::default().with_order_descending(true),
        )
        .limit(1)
        .collect()
        .map_err(failed)?;
    let value = groups
        .column("value")
        .ok()
        .and_then(|values| values.str().ok()?.get(0).map(str::to_owned));
    let first = Row(groups);
    let (mean, numbers) = (first.get("mean"), first.count("numbers"));
    // A small file has few rows everywhere: nothing stands out for that.
    let stands_out = whole.get("mean") > 0.0 && mean >= whole.get("mean") * LEAD;
    if value.is_none()
        || numbers >= FEW_ROWS
        || whole.count("numbers") < FEW_ROWS * 10
        || !stands_out
    {
        return Ok(None);
    }
    Ok(Some(DataCheck {
        kind: "few".to_owned(),
        column: Some(category.to_owned()),
        count: numbers,
        average: true,
        value: None,
        usual: None,
        figure: Some(mean),
        without: None,
        key: value,
    }))
}

fn column_checks(plan: &LazyFrame, column: &str, average: bool) -> Result<Vec<DataCheck>, String> {
    let all = number(column);
    let where_ = |condition: Expr| all.clone().filter(condition);
    let size = when(all.clone().lt(lit(0.0)))
        .then(lit(0.0) - all.clone())
        .otherwise(all.clone());
    let mut expressions = vec![
        all.clone().count().alias("numbers"),
        all.clone().sum().alias("sum"),
        all.clone().min().alias("min"),
        all.clone().max().alias("max"),
        where_(all.clone().eq(lit(0.0))).count().alias("zeros"),
        where_(all.clone().lt(lit(0.0))).count().alias("negatives"),
        where_(all.clone().lt(lit(0.0))).sum().alias("negative_sum"),
        // The value is one of the column, so one extreme cannot move it.
        size.clone()
            .filter(size.gt(lit(0.0)))
            .quantile(lit(0.99), QuantileMethod::Lower)
            .alias("usual"),
    ];
    for (index, code) in CODES.iter().enumerate() {
        expressions.push(
            where_(all.clone().eq(lit(*code)))
                .count()
                .alias(format!("code{index}")),
        );
    }
    let read = Row::of(plan, expressions)?;
    let numbers = read.count("numbers");
    if numbers < MIN_NUMBERS {
        return Ok(Vec::new());
    }
    let sum = read.get("sum");
    let figure = |sum: f64, numbers: usize| {
        if average {
            sum / numbers.max(1) as f64
        } else {
            sum
        }
    };
    let shown = figure(sum, numbers);
    let check = |kind: &str, count: usize| DataCheck {
        kind: kind.to_owned(),
        column: Some(column.to_owned()),
        count,
        average,
        value: None,
        usual: None,
        figure: Some(shown),
        without: None,
        key: None,
    };
    let mut checks = Vec::new();

    let mut coded = false;
    for (index, code) in CODES.into_iter().enumerate() {
        let count = read.count(&format!("code{index}"));
        let at_an_end = code == read.get("min") || code == read.get("max");
        let without = figure(sum - code * count as f64, numbers - count.min(numbers));
        if count >= MIN_CODE_ROWS && at_an_end && changes(shown, without) {
            coded = true;
            checks.push(DataCheck {
                value: Some(code),
                without: Some(without),
                ..check("codes", count)
            });
        }
    }

    let negatives = read.count("negatives");
    let usual = read.get("usual");
    // Around zero (a balance, a standardised score) there is no usual size.
    let centred = negatives as f64 > numbers as f64 * 0.2;
    if !coded && !centred && usual > 0.0 {
        let far = where_(
            all.clone()
                .gt(lit(usual * EXTREME_FACTOR))
                .or(all.clone().lt(lit(-usual * EXTREME_FACTOR))),
        );
        let extremes = Row::of(
            plan,
            vec![
                far.clone().count().alias("count"),
                far.clone().sum().alias("sum"),
                far.clone().min().alias("min"),
                far.max().alias("max"),
            ],
        )?;
        let count = extremes.count("count");
        let few = count as f64 <= (numbers as f64 * MAX_EXTREME_SHARE).max(MIN_CODE_ROWS as f64);
        let without = figure(sum - extremes.get("sum"), numbers - count.min(numbers));
        if count > 0 && few && changes(shown, without) {
            let (low, high) = (extremes.get("min"), extremes.get("max"));
            checks.push(DataCheck {
                value: Some(if low.abs() > high.abs() { low } else { high }),
                usual: Some(usual),
                without: Some(without),
                ..check("extremes", count)
            });
        }
    }

    let zeros = read.count("zeros");
    if average
        && negatives == 0
        && zeros < numbers
        && usual > 1.0
        && zeros as f64 >= numbers as f64 * MIN_ZERO_SHARE
    {
        checks.push(DataCheck {
            // The part of the numbers, for the sentence.
            value: Some(zeros as f64 / numbers as f64),
            without: Some(sum / (numbers - zeros) as f64),
            ..check("zeros", zeros)
        });
    }
    let taken = read.get("negative_sum");
    if !average && !centred && negatives > 0 && changes(shown, shown - taken) {
        checks.push(DataCheck {
            value: Some(taken),
            without: Some(shown - taken),
            ..check("negatives", negatives)
        });
    }
    Ok(checks)
}

/// A total written on every line of its order is added up once per line. The
/// amount depends on the key alone, and the key repeats.
fn repeated_amount(
    plan: &LazyFrame,
    profile: &DatasetProfile,
    column: &str,
) -> Result<Option<DataCheck>, String> {
    let rows = profile.row_count;
    let varied = |name: &str| {
        profile
            .columns
            .iter()
            .any(|known| known.name == name && known.unique_count >= MIN_KEY_VALUES)
    };
    if rows > MAX_KEY_ROWS || !varied(column) {
        return Ok(None);
    }
    let mut keys = profile
        .columns
        .iter()
        .filter(|key| {
            key.name != column
                && key.name != "_cambios"
                && key.privacy_signal.as_deref() == Some("identifier")
                && key.unique_count >= MIN_KEY_VALUES
                // At least one row in five repeats a key.
                && key.unique_count * 5 <= rows.saturating_sub(key.null_count) * 4
        })
        .collect::<Vec<_>>();
    // The finest key tells the order apart from its customer.
    keys.sort_by_key(|key| std::cmp::Reverse(key.unique_count));
    for key in keys.into_iter().take(MAX_KEYS) {
        let groups = plan
            .clone()
            .filter(col(key.name.as_str()).is_not_null())
            .group_by([col(key.name.as_str()).alias("key")])
            .agg([
                number(column).n_unique().alias("amounts"),
                number(column).first().alias("amount"),
                number(column).sum().alias("sum"),
                len().cast(DataType::UInt64).alias("rows"),
            ]);
        let read = Row::of(
            &groups,
            vec![
                col("amounts").max().alias("amounts"),
                col("amount").sum().alias("once"),
                col("sum").sum().alias("sum"),
                col("rows")
                    .filter(col("rows").gt(lit(1)))
                    .sum()
                    .alias("rows"),
            ],
        )?;
        let (once, sum) = (read.get("once"), read.get("sum"));
        if read.count("amounts") == 1 && changes(sum, once) {
            return Ok(Some(DataCheck {
                kind: "repeated".to_owned(),
                column: Some(column.to_owned()),
                count: read.count("rows"),
                average: false,
                value: None,
                usual: None,
                figure: Some(sum),
                without: Some(once),
                key: Some(key.name.clone()),
            }));
        }
    }
    Ok(None)
}
