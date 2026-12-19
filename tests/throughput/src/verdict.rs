//! The automated lossless verdict (MS-013 section 8.2): common points show
//! no missing and no duplicate, every loss counter is 0, every queue slope
//! is at most 0, and for file modes `is_success()`. Every failed condition
//! is named; a condition that could not be evaluated is listed apart and
//! never counts as passed silently.

/// One subscriber's counts, from its own process.
#[derive(Clone, Debug, Default)]
pub struct ClientFacts {
    pub id: usize,
    pub unique: u64,
    pub duplicates: u64,
    pub bad_header: u64,
    pub gap_events: u64,
    /// The stream ended in the way its kind ends cleanly (End event, or the
    /// server closing a plain stream), not by error or by the parent's stop.
    pub ended: bool,
    /// What the end was, for the message.
    pub end_note: String,
    /// Records handed off whose ACK was unconfirmed (End event, or flush).
    pub ack_unknown: u64,
    /// The client returned a result line at all.
    pub reported: bool,
}

/// File-side shutdown facts.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileFacts {
    pub is_success: bool,
    pub totals_complete: bool,
}

/// Everything the verdict reads.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub generated: u64,
    pub accepted: u64,
    pub clients: Vec<ClientFacts>,
    /// Final loss counters of the new network path: `(name, records)`.
    pub losses: Option<Vec<(&'static str, u64)>>,
    /// The network report is final (`finalized`).
    pub net_finalized: Option<bool>,
    /// 60 s slope of each queue length and its standard error; `None` when
    /// it could not be fitted.
    pub slopes: Vec<(&'static str, Option<(f64, f64)>)>,
    pub slope_tolerance: f64,
    /// A queue grows when its slope exceeds `tolerance + sigma * stderr`;
    /// `sigma = 0` is the strict "slope <= tolerance" rule.
    pub slope_sigma: f64,
    pub file: Option<FileFacts>,
    pub shutdown_closed: bool,
    /// A mode with the new network output returned no network report.
    pub net_report_missing: bool,
    /// `FacadeReport::is_success()`; `None` when there was no report.
    pub core_success: Option<bool>,
}

/// Verdict and the reasons behind it.
#[derive(Clone, Debug)]
pub struct Verdict {
    /// `true` only when nothing failed AND every condition was evaluated.
    pub lossless: bool,
    /// `"lossless"`, `"lossy"` (a condition failed) or `"unevaluated"`
    /// (nothing failed, but a condition could not be evaluated: not a pass).
    pub state: &'static str,
    pub failed: Vec<String>,
    pub unchecked: Vec<String>,
}

pub fn judge(f: &Facts) -> Verdict {
    let mut failed = Vec::new();
    let mut unchecked = Vec::new();
    // Point 1 against point 2: the RT path refused something.
    if f.generated != f.accepted {
        failed.push(format!(
            "refused: generated {} but RT accepted {}",
            f.generated, f.accepted
        ));
    }
    if f.net_report_missing {
        failed.push("network report missing from the shutdown report".into());
    }
    // File modes judge this through `file`; a network-only logger has no
    // file, so the shutdown report's own verdict is checked here.
    if f.file.is_none() && f.core_success == Some(false) {
        failed.push("shutdown: FacadeReport::is_success() is false".into());
    }
    if !f.shutdown_closed {
        failed.push("shutdown: not Closed within the deadline".into());
    }
    for c in &f.clients {
        let who = format!("subscriber {}", c.id);
        if !c.reported {
            failed.push(format!("{who}: no result"));
            continue;
        }
        // Point 2 against point 3.
        match c.unique.cmp(&f.accepted) {
            std::cmp::Ordering::Less => failed.push(format!(
                "missing: {who} got {} unique of {} accepted",
                c.unique, f.accepted
            )),
            std::cmp::Ordering::Greater => failed.push(format!(
                "unknown ids: {who} got {} unique, only {} accepted",
                c.unique, f.accepted
            )),
            std::cmp::Ordering::Equal => {}
        }
        if c.duplicates > 0 {
            failed.push(format!("duplicates: {who} {}", c.duplicates));
        }
        if c.bad_header > 0 {
            failed.push(format!("bad header: {who} {}", c.bad_header));
        }
        if c.gap_events > 0 {
            failed.push(format!("gap: {who} {} Gap events", c.gap_events));
        }
        if !c.ended {
            failed.push(format!("client end: {who} {}", c.end_note));
        }
        if c.ack_unknown > 0 {
            failed.push(format!("ack unknown: {who} {}", c.ack_unknown));
        }
    }
    if let Some(losses) = &f.losses {
        for (name, records) in losses {
            if *records > 0 {
                failed.push(format!("loss counter {name}: {records}"));
            }
        }
    }
    if f.net_finalized == Some(false) {
        failed.push("network report not finalized".into());
    }
    for (name, slope) in &f.slopes {
        match slope {
            Some((s, se)) if *s > f.slope_tolerance + f.slope_sigma * se => failed.push(format!(
                "queue slope {name}: {s:.3} records/s (stderr {se:.3}) > {} + {} sigma",
                f.slope_tolerance, f.slope_sigma
            )),
            Some(_) => {}
            None => unchecked.push(format!("queue slope {name}: fewer than 3 samples")),
        }
    }
    if let Some(file) = f.file {
        if !file.is_success {
            failed.push("file: Shutdown::is_success() is false".into());
        }
        if !file.totals_complete {
            failed.push("file: completion totals not all complete".into());
        }
    }
    let state = if !failed.is_empty() {
        "lossy"
    } else if !unchecked.is_empty() {
        "unevaluated"
    } else {
        "lossless"
    };
    Verdict {
        lossless: state == "lossless",
        state,
        failed,
        unchecked,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn good() -> Facts {
        Facts {
            generated: 100,
            accepted: 100,
            clients: vec![ClientFacts {
                id: 0,
                unique: 100,
                ended: true,
                reported: true,
                ..ClientFacts::default()
            }],
            losses: Some(vec![("ring_full", 0), ("gap", 0)]),
            net_finalized: Some(true),
            slopes: vec![("ring", Some((0.0, 0.0)))],
            slope_tolerance: 0.0,
            slope_sigma: 3.0,
            file: Some(FileFacts {
                is_success: true,
                totals_complete: true,
            }),
            shutdown_closed: true,
            net_report_missing: false,
            core_success: Some(true),
        }
    }

    #[test]
    fn a_clean_run_is_lossless() {
        let v = judge(&good());
        assert!(v.lossless, "{:?}", v.failed);
    }

    #[test]
    fn an_unevaluated_slope_is_not_a_pass_in_either_rule() {
        for sigma in [3.0, 0.0] {
            let mut f = good();
            f.slope_sigma = sigma;
            f.slopes = vec![("ring", None)];
            let v = judge(&f);
            assert!(v.failed.is_empty() && v.unchecked.len() == 1);
            assert!(!v.lossless, "sigma {sigma}");
            assert_eq!(v.state, "unevaluated");
        }
    }

    #[test]
    fn a_network_only_run_needs_its_report_and_a_successful_core() {
        let mut f = good();
        f.file = None;
        f.net_report_missing = true;
        f.core_success = Some(false);
        let v = judge(&f);
        assert!(
            v.failed
                .iter()
                .any(|m| m.contains("network report missing"))
        );
        assert!(v.failed.iter().any(|m| m.contains("is_success")));
    }

    #[test]
    fn strict_sigma_zero_fails_a_slope_that_the_noise_band_accepts() {
        let mut f = good();
        f.slopes = vec![("in_queue", Some((0.03, 0.05)))];
        assert!(judge(&f).lossless);
        f.slope_sigma = 0.0;
        assert!(!judge(&f).lossless);
    }

    #[test]
    fn each_failure_is_named() {
        let mut f = good();
        f.generated = 101;
        f.clients[0].unique = 99;
        f.clients[0].duplicates = 2;
        f.losses = Some(vec![("ring_full", 3)]);
        f.slopes = vec![("in_queue", Some((0.5, 0.1))), ("ack_pending", None)];
        f.file = Some(FileFacts::default());
        let v = judge(&f);
        assert!(!v.lossless);
        for needle in [
            "refused",
            "missing",
            "duplicates",
            "loss counter ring_full",
            "queue slope in_queue",
            "is_success",
            "completion totals",
        ] {
            assert!(
                v.failed.iter().any(|m| m.contains(needle)),
                "{needle}: {:?}",
                v.failed
            );
        }
        assert_eq!(v.unchecked.len(), 1);
    }
}
