use agent360_sdk::{DiagnosticReason, MemoryRunStore, Result, RunStatus, evaluation::*};
use std::cell::Cell;
fn dataset(revision: &str, scorer: &str) -> Dataset {
    Dataset {
        revision: revision.into(),
        scorer: scorer.into(),
        cases: [("qualification", 1), ("follow-up", 0), ("malformed", 0)]
            .map(|(name, count)| {
                (
                    name.to_owned(),
                    Case {
                        fixture: name.into(),
                        expected_receipts: count,
                        expected_status: RunStatus::Succeeded,
                    },
                )
            })
            .into(),
    }
}
fn fact(run: &str, receipts: u32) -> Fact {
    Fact {
        status: RunStatus::Succeeded,
        run: run.into(),
        receipts,
        diagnostics: None,
    }
}
#[test]
fn pinned_gtm_suite_and_exporter_outage() -> Result<()> {
    let db = MemoryRunStore::default();
    let granted = Cell::new(true);
    let check = |_: &str| granted.get();
    let e = Experiments::new(&db, "tenant", "app", &check)?;
    let first = dataset("v1", "exact-v1");
    e.publish(&first)?;
    e.start("before", "v1", "r1")?;
    let mut edited = dataset("v2", "exact-v1");
    edited.cases.remove("malformed");
    e.publish(&edited)?;
    assert_eq!(e.experiment("before")?.dataset, first);
    e.start("after", "v2", "r2")?;
    assert!(e.compare("before", "after").is_err());
    for _ in 0..2 {
        assert_eq!(
            e.evaluate("before", "qualification", fact("r", 1), &Exact)?,
            Score::BasisPoints(10000)
        );
    }
    let mut recovered = fact("fallback", 0);
    recovered.diagnostics = Some(Diagnostics {
        run: "fallback".into(),
        stage: Stage::Policy,
        duration_ms: 12,
        reason: Some(DiagnosticReason::QualificationGuard),
        fallback: true,
        trace_available: false,
    });
    e.evaluate("before", "malformed", recovered, &Exact)?;
    e.evaluate("before", "follow-up", fact("follow", 0), &Exact)?;
    let r = e.report("before")?;
    assert_eq!(
        (r.scored, r.fallback, r.unavailable, r.total_basis_points),
        (3, 1, 3, 30000)
    );
    let (saved, _) = e.result("before", "malformed")?;
    assert_eq!(saved.status, RunStatus::Succeeded);
    let evidence = saved.diagnostics.unwrap();
    assert!(evidence.fallback && !evidence.trace_available);
    granted.set(false);
    assert!(e.result("before", "malformed").is_err());
    assert!(e.report("before").is_err());
    assert!(
        Experiments::new(&db, "other", "app", &|_| true)?
            .experiment("before")
            .is_err()
    );
    Ok(())
}
struct Judge;
impl Scorer for Judge {
    fn revision(&self) -> &str {
        "judge-v2"
    }
    fn score(&self, c: &Case, _: &Fact) -> Score {
        match c.fixture.as_str() {
            "qualification" => Score::Timeout,
            "follow-up" => Score::Skipped,
            _ => Score::BasisPoints(0),
        }
    }
}
#[test]
fn skipped_cases_timeouts_and_unknown_prices() -> Result<()> {
    let db = MemoryRunStore::default();
    let e = Experiments::new(&db, "local", "gtm", &|_| true)?;
    let d = dataset("v1", "judge-v2");
    e.publish(&d)?;
    e.start("test", "v1", "release")?;
    for name in d.cases.keys() {
        e.evaluate("test", name, fact(name, 0), &Judge)?;
    }
    let r = e.report("test")?;
    assert_eq!((r.scored, r.skipped, r.errors), (1, 1, 1));
    let mut u = Usage {
        model: "local".into(),
        units: 3,
        price: None,
    };
    for _ in 0..2 {
        e.record_usage("unknown", &u)?;
    }
    for (currency, rate) in [("USD", 2), ("EUR", 0)] {
        u.price = Some(Price {
            revision: currency.into(),
            currency: currency.into(),
            micros_per_unit: rate,
        });
        e.record_usage(currency, &u)?;
    }
    let t = e.totals()?;
    assert_eq!(t.unknown, 1);
    assert_eq!(t.micros["USD"], 6);
    assert_eq!(t.micros["EUR"], 0);
    assert!(e.record_usage("unknown", &u).is_err());
    Ok(())
}
