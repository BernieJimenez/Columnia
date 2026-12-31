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
/// A few more are told too when the figure is mostly theirs.
const MAX_HEAVY_SHARE: f64 = 0.005;
const HEAVY_EFFECT: f64 = 0.1;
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
/// Groups read from the top of an average while they have few rows.
const MAX_LEADERS: IdxSize = 50;
/// More than this part of negatives is how the column is, not a mistake.
const MAX_NEGATIVE_SHARE: f64 = 0.05;
/// Names of columns where going under zero is ordinary: any word that starts
/// with one of the stems, or equals one of the short words.
const SIGNED_STEMS: [&str; 18] = [
    "gananc",
    "profit",
    "gain",
    "perdid",
    "saldo",
    "balance",
    "diferenc",
    "differenc",
    "variac",
    "change",
    "temperat",
    "latitud",
    "longitud",
    "margen",
    "margin",
    "crecim",
    "growth",
    "devol",
];
const SIGNED_WORDS: [&str; 9] = [
    "delta", "diff", "net", "neto", "temp", "lat", "lon", "lng", "loss",
];
/// Odd values this rare in a category are looked for in other columns.
const MAX_MISPLACED_SHARE: f64 = 0.005;
/// Bounds that keep the search cheap on big files.
const MAX_CATEGORY_VALUES: usize = 1_000;
const MAX_SHAPED_VALUES: usize = 5_000;
const MAX_SHAPED_LENGTH: usize = 20;
const MAX_SHAPED_COLUMNS: usize = 8;
/// A column written one way holds it in this part of its rows, in this many shapes.
const SHAPED_SHARE: f64 = 0.9;
const MAX_SHAPES: usize = 3;
const MAX_EXAMPLES: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCheck {
    /// "extremes", "codes", "zeros", "negatives", "rareNegatives", "repeated",
    /// "few", "misplaced" or "duplicates".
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
    /// value of `column` whose average comes from few rows. "misplaced": the
    /// column the values seem to belong to.
    pub(super) key: Option<String>,
    /// "few" over several groups: all of them. "misplaced": some of the values.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) names: Vec<String>,
    /// "few" over several groups: the fewest rows of one; `count` is the most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) fewest: Option<usize>,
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
    for category in categories {
        checks.extend(misplaced_values(plan, profile, category)?);
    }
    if profile.duplicate_row_count > 0 {
        checks.push(DataCheck {
            kind: "duplicates".to_owned(),
            count: profile.duplicate_row_count,
            ..DataCheck::default()
        });
    }
    Ok(checks)
}

/// The leading bars of an average, when they stand out thanks to a few rows.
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
    // A small file has few rows everywhere: nothing stands out for that.
    let mean = whole.get("mean");
    if mean <= 0.0 || whole.count("numbers") < FEW_ROWS * 10 {
        return Ok(None);
    }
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
            ["mean", "value"],
            SortMultipleOptions::default().with_order_descending_multi([true, false]),
        )
        .limit(MAX_LEADERS)
        .collect()
        .map_err(failed)?;
    let values = groups
        .column("value")
        .and_then(|c| c.str())
        .map_err(failed)?;
    let means = groups
        .column("mean")
        .and_then(|c| c.f64())
        .map_err(failed)?;
    let numbers = groups
        .column("numbers")
        .and_then(|c| c.u64())
        .map_err(failed)?;
    let leaders = values
        .iter()
        .zip(means.iter())
        .zip(numbers.iter())
        .map_while(|((value, group), rows)| {
            let (value, rows) = (value?, rows? as usize);
            (rows < FEW_ROWS && group? >= mean * LEAD).then(|| (value.to_owned(), rows))
        })
        .collect::<Vec<_>>();
    let Some((first, rows)) = leaders.first().cloned() else {
        return Ok(None);
    };
    let found = DataCheck {
        kind: "few".to_owned(),
        column: Some(category.to_owned()),
        count: rows,
        average: true,
        ..DataCheck::default()
    };
    Ok(Some(if leaders.len() == 1 {
        DataCheck {
            figure: means.get(0),
            key: Some(first),
            ..found
        }
    } else {
        DataCheck {
            count: leaders.iter().map(|(_, rows)| *rows).max().unwrap_or(rows),
            fewest: leaders.iter().map(|(_, rows)| *rows).min(),
            names: leaders.into_iter().map(|(value, _)| value).collect(),
            ..found
        }
    }))
}

/// Whether going under zero is ordinary for a column of this name.
fn signed_name(column: &str) -> bool {
    // «netProfit» is two words.
    let mut spaced = String::new();
    let mut lower = false;
    for character in column.chars() {
        if lower && character.is_uppercase() {
            spaced.push(' ');
        }
        lower = character.is_lowercase();
        spaced.push(character);
    }
    normalize_text_value(&spaced, true)
        .split(|character: char| !character.is_alphanumeric())
        .any(|word| {
            SIGNED_WORDS.contains(&word) || SIGNED_STEMS.iter().any(|stem| word.starts_with(stem))
        })
}

/// How a value is written: «74 min» and «102 min» are both «0 min».
fn shape(value: &str) -> String {
    let mut shape = String::with_capacity(value.len());
    for character in value.chars() {
        if !character.is_ascii_digit() {
            shape.push(character);
        } else if !shape.ends_with('0') {
            shape.push('0');
        }
    }
    shape
}

/// Numbers with a word: a shape that tells columns apart.
fn telling(shape: &str) -> bool {
    shape.contains('0') && shape.chars().any(char::is_alphabetic)
}

/// The values of a text column with their rows, in order of appearance.
fn value_rows(plan: &LazyFrame, column: &str) -> Result<Vec<(String, usize)>, String> {
    let read = plan
        .clone()
        .filter(col(column).is_not_null())
        .group_by_stable([col(column).cast(DataType::String).alias("value")])
        .agg([len().cast(DataType::UInt64).alias("rows")])
        .collect()
        .map_err(failed)?;
    let values = read.column("value").and_then(|c| c.str()).map_err(failed)?;
    let rows = read.column("rows").and_then(|c| c.u64()).map_err(failed)?;
    Ok(values
        .iter()
        .zip(rows.iter())
        .filter_map(|(value, rows)| Some((value?.to_owned(), rows? as usize)))
        .collect())
}

/// The rows of every shape, and of all of them.
fn shape_rows(values: &[(String, usize)]) -> (HashMap<String, usize>, usize) {
    let mut shapes = HashMap::new();
    let mut total = 0;
    for (value, rows) in values {
        *shapes.entry(shape(value)).or_insert(0) += rows;
        total += rows;
    }
    (shapes, total)
}

/// A handful of values of a shown category written as another column writes
/// all of its own: a duration among the ratings.
fn misplaced_values(
    plan: &LazyFrame,
    profile: &DatasetProfile,
    category: &str,
) -> Result<Option<DataCheck>, String> {
    let text = |column: &&ColumnProfile| column.data_type == "str" && column.name != "_cambios";
    if !profile
        .columns
        .iter()
        .filter(text)
        .any(|column| column.name == category && column.unique_count <= MAX_CATEGORY_VALUES)
    {
        return Ok(None);
    }
    let values = value_rows(plan, category)?;
    let (shapes, total) = shape_rows(&values);
    let rare = total as f64 * MAX_MISPLACED_SHARE;
    let odd = values
        .iter()
        .filter(|(value, _)| {
            let shape = shape(value);
            telling(&shape) && shapes[&shape] as f64 <= rare
        })
        .collect::<Vec<_>>();
    if odd.is_empty() || odd.iter().map(|(_, rows)| *rows).sum::<usize>() as f64 > rare {
        return Ok(None);
    }
    let others = profile
        .columns
        .iter()
        .filter(text)
        .filter(|column| {
            column.name != category
                && column.unique_count <= MAX_SHAPED_VALUES
                && column
                    .maximum_length
                    .is_some_and(|length| length <= MAX_SHAPED_LENGTH)
        })
        .take(MAX_SHAPED_COLUMNS);
    for other in others {
        let (shapes, total) = shape_rows(&value_rows(plan, &other.name)?);
        let mut common = shapes.into_iter().collect::<Vec<_>>();
        common.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
        common.truncate(MAX_SHAPES);
        let covered = common.iter().map(|(_, rows)| rows).sum::<usize>();
        if total < MIN_NUMBERS || (covered as f64) < total as f64 * SHAPED_SHARE {
            continue;
        }
        // Every one of them must be telling, or the column has no one way.
        if !common.iter().all(|(shape, _)| telling(shape)) {
            continue;
        }
        let found = odd
            .iter()
            .filter(|(value, _)| {
                let shape = shape(value);
                common.iter().any(|(known, _)| *known == shape)
            })
            .collect::<Vec<_>>();
        if !found.is_empty() {
            return Ok(Some(DataCheck {
                kind: "misplaced".to_owned(),
                column: Some(category.to_owned()),
                count: found.iter().map(|(_, rows)| *rows).sum(),
                key: Some(other.name.clone()),
                names: found
                    .iter()
                    .take(MAX_EXAMPLES)
                    .map(|(value, _)| value.clone())
                    .collect(),
                ..DataCheck::default()
            }));
        }
    }
    Ok(None)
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
        ..DataCheck::default()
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
        let heavy = count as f64 <= numbers as f64 * MAX_HEAVY_SHARE
            && (shown - without).abs() > shown.abs() * HEAVY_EFFECT;
        if count > 0 && (few || heavy) && changes(shown, without) {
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
    // A few values under zero where all the rest are not: told even when they
    // hardly move the average.
    if average
        && !coded
        && negatives > 0
        && negatives as f64 <= numbers as f64 * MAX_NEGATIVE_SHARE
        && !signed_name(column)
    {
        checks.push(DataCheck {
            value: Some(read.get("min")),
            ..check("rareNegatives", negatives)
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
        // The lines without a key are added up in both figures, as the card does.
        let loose = if key.null_count == 0 {
            0.0
        } else {
            let unkeyed = plan.clone().filter(col(key.name.as_str()).is_null());
            Row::of(&unkeyed, vec![number(column).sum().alias("sum")])?.get("sum")
        };
        let (once, sum) = (read.get("once") + loose, read.get("sum") + loose);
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
                ..DataCheck::default()
            }));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checks_of(frame: &DataFrame, metric: &str, categories: &[&str]) -> Vec<DataCheck> {
        let metrics: Vec<ReportMetric> = vec![serde_json::from_value(
            serde_json::json!({ "kind": "average", "column": metric }),
        )
        .unwrap()];
        let mut found = data_checks(
            &frame.clone().lazy(),
            &profile_dataset(frame).unwrap(),
            &metrics,
            &categories
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        // The invented rows repeat; that is not what is tested here.
        found.retain(|check| check.kind != "duplicates");
        found
    }

    #[test]
    fn a_few_negatives_among_positives_are_told_unless_the_column_is_signed() {
        let values = (0..1_000)
            .map(|row| {
                if row % 100 == 0 {
                    -0.5
                } else {
                    100.0 + (row % 7) as f64
                }
            })
            .collect::<Vec<f64>>();
        let many = (0..1_000)
            .map(|row| if row % 10 == 0 { -1.0 } else { 100.0 })
            .collect::<Vec<f64>>();
        let frame = df!(
            "Demand Forecast" => values.clone(),
            "netProfit" => values.clone(),
            "Variación" => values,
            "often" => many,
        )
        .unwrap();
        let found = checks_of(&frame, "Demand Forecast", &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (found[0].kind.as_str(), found[0].count, found[0].value),
            ("rareNegatives", 10, Some(-0.5))
        );
        for column in ["netProfit", "Variación", "often"] {
            assert!(checks_of(&frame, column, &[]).is_empty(), "{column}");
        }
    }

    #[test]
    fn a_repeated_total_counts_the_lines_without_a_key_too() {
        // 40 orders of three lines with their total on each, and 30 loose lines.
        let key = (0..150)
            .map(|row| (row < 120).then(|| format!("P-{}", row / 3)))
            .collect::<Vec<_>>();
        let total = (0..150)
            .map(|row| {
                f64::from(if row < 120 {
                    100 + row / 3
                } else {
                    1_000 + row
                })
            })
            .collect::<Vec<_>>();
        let all = total.iter().sum::<f64>();
        let once = all
            - (0..40)
                .map(|order| 2.0 * f64::from(100 + order))
                .sum::<f64>();
        let frame = df!("order_id" => key, "total" => total).unwrap();
        let metric = serde_json::json!({ "kind": "sum", "column": "total" });
        let found = data_checks(
            &frame.clone().lazy(),
            &profile_dataset(&frame).unwrap(),
            &[serde_json::from_value(metric).unwrap()],
            &[],
        )
        .unwrap();
        let repeated = found.iter().find(|check| check.kind == "repeated").unwrap();
        assert_eq!((repeated.figure, repeated.without), (Some(all), Some(once)));
    }

    #[test]
    fn every_leading_group_of_few_rows_goes_in_one_check() {
        // WI 1 row, IN 3, UT 2, then NV with enough rows to stop.
        let mut state = vec!["WI", "IN", "IN", "IN", "UT", "UT"];
        let mut range = vec![220.0, 160.0, 160.0, 160.0, 150.0, 150.0];
        state.extend(vec!["NV"; 20]);
        range.extend(vec![110.0; 20]);
        state.extend(vec!["WA"; 500]);
        range.extend(vec![40.0; 500]);
        let frame = df!("State" => state, "range" => range).unwrap();
        let found = checks_of(&frame, "range", &["State"]);
        let few = found.iter().find(|check| check.kind == "few").unwrap();
        assert_eq!(few.names, ["WI", "IN", "UT"]);
        assert_eq!(
            (few.fewest, few.count, few.key.as_deref()),
            (Some(1), 3, None)
        );
    }

    #[test]
    fn durations_among_the_ratings_are_told_and_ordinary_rare_values_are_not() {
        let rows = 1_000;
        let rating = (0..rows)
            .map(|row| match row {
                10 => "74 min",
                20 => "84 min",
                30 => "66 min",
                40 => "NC-17",
                _ => ["TV-MA", "PG-13", "R", "TV-14"][row % 4],
            })
            .collect::<Vec<_>>();
        let duration = (0..rows)
            .map(|row| match row % 10 {
                0 => "1 Season".to_owned(),
                1 => format!("{} Seasons", 2 + row % 5),
                _ => format!("{} min", 60 + row % 90),
            })
            .collect::<Vec<_>>();
        // One brand of one row, and codes that are not written any one way.
        let brand = (0..rows)
            .map(|row| if row == 5 { "Ferrari" } else { "Kia" })
            .collect::<Vec<_>>();
        let frame = df!(
            "rating" => rating,
            "duration" => duration,
            "brand" => brand,
            "year" => (0..rows).map(|row| 2_000 + (row % 20) as i64).collect::<Vec<_>>(),
        )
        .unwrap();
        let found = checks_of(&frame, "year", &["rating", "brand"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, "misplaced");
        assert_eq!(
            (found[0].column.as_deref(), found[0].key.as_deref()),
            (Some("rating"), Some("duration"))
        );
        assert_eq!(found[0].count, 3);
        assert_eq!(found[0].names, ["74 min", "84 min", "66 min"]);
    }
}
