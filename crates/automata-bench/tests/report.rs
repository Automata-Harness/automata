//! The report's contract: four numbers or a refusal, and a derived aggregate.
//!
//! The evidence test is [`a_report_has_four_numbers`]: it removes each of the
//! numbers from a complete document in turn and requires the parser to refuse
//! with [`BenchError::MissingNumber`] naming that number and its task. A report
//! that defaulted a missing number to zero would pass every other test in this
//! file, which is why this one is the item's evidence.

use std::error::Error;

use automata_bench::report::{self, CURRENCY, CURRENCY_NOT_RECORDED, NUMBERS};
use automata_bench::{Acceptance, BenchError, Measurement, Report, Source, TaskReport};

fn sample() -> Result<Report, Box<dyn Error>> {
    Ok(Report::new(
        Source::Reference,
        "reference-script",
        "reference-script",
        vec![
            TaskReport::new(
                "a-task",
                Acceptance::Accepted,
                Measurement::new(1_000, 10, 100, 5),
            ),
            TaskReport::new(
                "b-task",
                Acceptance::Rejected,
                Measurement::new(3_000, 30, 300, 15),
            ),
        ],
    )?)
}

/// The document with `field` removed from every task row.
fn without_field(text: &str, field: &str) -> String {
    let needle = format!("{field}=");
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with("task ") {
            let kept: Vec<&str> = line
                .split(' ')
                .filter(|word| !word.starts_with(&needle))
                .collect();
            out.push_str(&kept.join(" "));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// The document with one aggregate line's `field` changed to `value`.
fn with_aggregate(text: &str, line_prefix: &str, field: &str, value: u128) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with(line_prefix) {
            let mut words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            for word in &mut words {
                if let Some(name) = word.strip_prefix(field)
                    && name.starts_with('=')
                {
                    *word = format!("{field}={value}");
                }
            }
            out.push_str(&words.join(" "));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

#[test]
fn a_report_has_four_numbers() -> Result<(), Box<dyn Error>> {
    let report = sample()?;
    let text = report.render();
    assert_eq!(
        report::parse(&text)?.render(),
        text,
        "a complete report must round-trip unchanged"
    );
    for number in NUMBERS {
        let damaged = without_field(&text, number);
        assert_ne!(damaged, text, "the row carries {number}, so it can lose it");
        match report::parse(&damaged) {
            Err(BenchError::MissingNumber {
                task,
                number: named,
            }) => {
                assert_eq!(named, number, "the refusal names the absent number");
                assert!(!task.is_empty(), "the refusal names the task");
            }
            Err(other) => {
                panic!("removing {number} was refused as {other}, not as a missing number");
            }
            Ok(_) => panic!("a report without {number} was accepted"),
        }
    }
    Ok(())
}

#[test]
fn a_measured_zero_is_not_a_missing_number() -> Result<(), Box<dyn Error>> {
    let report = Report::new(
        Source::Live,
        "p",
        "m",
        vec![TaskReport::new(
            "nothing-spent",
            Acceptance::Accepted,
            Measurement::new(0, 0, 0, 0),
        )],
    )?;
    let text = report.render();
    let parsed = report::parse(&text)?;
    assert_eq!(parsed.tasks()[0].measurement().cost_micros(), 0);
    assert_eq!(parsed.tasks()[0].measurement().tokens_in(), 0);
    assert_eq!(parsed.tasks()[0].measurement().tokens_out(), 0);
    assert_eq!(parsed.render(), text);
    Ok(())
}

#[test]
fn the_aggregate_is_recomputed_and_a_stale_one_is_refused() -> Result<(), Box<dyn Error>> {
    let text = sample()?.render();
    let damaged = with_aggregate(&text, "aggregate mean ", "cost_micros", 1_999);
    assert_ne!(damaged, text, "the mean line carries cost_micros");
    match report::parse(&damaged) {
        Err(BenchError::AggregateMismatch { field, .. }) => assert_eq!(field, "mean"),
        other => panic!("a stale mean was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn a_count_that_disagrees_with_the_rows_is_refused() -> Result<(), Box<dyn Error>> {
    let text = sample()?.render();
    let damaged = text.replace("tasks 2", "tasks 3");
    assert_ne!(damaged, text);
    match report::parse(&damaged) {
        Err(BenchError::AggregateMismatch {
            field,
            stated,
            derived,
        }) => {
            assert_eq!(field, "tasks");
            assert_eq!(stated, "3");
            assert_eq!(derived, "2");
        }
        other => panic!("a wrong task count was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn cost_per_point_is_cost_per_percentage_point() -> Result<(), Box<dyn Error>> {
    // 1_000 micro-credits over four tasks, two accepted: 50 points, so 20
    // micro-credits per point. This is the item's comparison: 55% at 1.04 is
    // 1.04/55, and 66% at 14.19 is 14.19/66.
    let mut rows = Vec::new();
    for (index, (acceptance, cost)) in [
        (Acceptance::Accepted, 100_u64),
        (Acceptance::Accepted, 200),
        (Acceptance::Rejected, 300),
        (Acceptance::Rejected, 400),
    ]
    .into_iter()
    .enumerate()
    {
        rows.push(TaskReport::new(
            format!("task-{index}"),
            acceptance,
            Measurement::new(cost, 1, 1, 1),
        ));
    }
    let report = Report::new(Source::Live, "p", "m", rows)?;
    assert_eq!(report.aggregate().accepted(), 2);
    assert_eq!(report.aggregate().cost_per_point_micros(), Some(20));
    Ok(())
}

#[test]
fn nothing_accepted_means_no_cost_per_point() -> Result<(), Box<dyn Error>> {
    let report = Report::new(
        Source::Live,
        "p",
        "m",
        vec![
            TaskReport::new(
                "a",
                Acceptance::Rejected,
                Measurement::new(1_000, 10, 100, 5),
            ),
            TaskReport::new(
                "b",
                Acceptance::Rejected,
                Measurement::new(2_000, 20, 200, 10),
            ),
        ],
    )?;
    assert_eq!(report.aggregate().cost_per_point_micros(), None);
    let text = report.render();
    assert!(
        text.contains("aggregate cost_per_point_micros not-computed"),
        "an undefined ratio is printed as undefined, not as zero:\n{text}"
    );
    assert_eq!(report::parse(&text)?.render(), text);
    Ok(())
}

#[test]
fn the_mean_is_floor_integer_arithmetic_and_the_median_is_the_middle() -> Result<(), Box<dyn Error>>
{
    let costs = [1_u64, 2, 4];
    let rows = costs
        .iter()
        .enumerate()
        .map(|(index, cost)| {
            TaskReport::new(
                format!("task-{index}"),
                Acceptance::Accepted,
                Measurement::new(*cost, 10, 1, 1),
            )
        })
        .collect();
    let report = Report::new(Source::Live, "p", "m", rows)?;
    let aggregate = report.aggregate();
    assert_eq!(aggregate.mean().cost_micros(), 2, "7 / 3 floors to 2");
    assert_eq!(aggregate.median().cost_micros(), 2);
    Ok(())
}

#[test]
fn the_median_of_an_even_count_is_the_middle_pair() -> Result<(), Box<dyn Error>> {
    let rows = [10_u64, 20]
        .iter()
        .enumerate()
        .map(|(index, cost)| {
            TaskReport::new(
                format!("task-{index}"),
                Acceptance::Accepted,
                Measurement::new(*cost, 1, 1, 1),
            )
        })
        .collect();
    let report = Report::new(Source::Live, "p", "m", rows)?;
    assert_eq!(report.aggregate().median().cost_micros(), 15);
    Ok(())
}

#[test]
fn the_currency_absence_is_the_one_telemetry_states() -> Result<(), Box<dyn Error>> {
    let text = sample()?.render();
    assert!(
        text.contains(&format!("currency {CURRENCY}")),
        "the report states that no currency is recorded:\n{text}"
    );
    assert!(CURRENCY_NOT_RECORDED.contains("currency"));
    assert!(
        automata_telemetry::cost::NOT_RECORDED
            .iter()
            .any(|line| line.contains("currency")),
        "the report and automata-telemetry must agree about what the log does not carry"
    );
    Ok(())
}

#[test]
fn a_report_of_zero_tasks_is_refused() -> Result<(), Box<dyn Error>> {
    match Report::new(Source::Live, "p", "m", Vec::new()) {
        Err(BenchError::CannotRun { reason }) => {
            assert!(
                reason.contains("zero tasks"),
                "the refusal says why: {reason}"
            );
        }
        other => panic!("an empty report was not refused: {other:?}"),
    }
    Ok(())
}

#[test]
fn a_task_row_that_is_not_in_ascending_order_is_refused() -> Result<(), Box<dyn Error>> {
    let text = sample()?.render();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let first = lines
        .iter()
        .position(|line| line.starts_with("task "))
        .ok_or("the sample has no task line")?;
    lines.swap(first, first + 1);
    let damaged = lines.join("\n") + "\n";
    match report::parse(&damaged) {
        Err(BenchError::Document { reason, .. }) => {
            assert!(
                reason.contains("ascending"),
                "the refusal says why: {reason}"
            );
        }
        other => panic!("an unordered report was not refused: {other:?}"),
    }
    Ok(())
}
