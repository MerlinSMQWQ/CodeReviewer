use std::process::Command;

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hotspot {
    pub symbol: String,
    pub self_ms: f64,
    pub total_ms: f64,
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfilerSummary {
    pub backend: String,
    pub narrative: String,
    pub hotspots: Vec<Hotspot>,
}

pub fn probe_instruments() -> Result<bool> {
    let output = Command::new("xcrun").args(["xctrace", "version"]).output();
    match output {
        Ok(output) => Ok(output.status.success()),
        Err(_) => Ok(false),
    }
}

pub fn summarize_instruments_fixture(raw: &str) -> Result<ProfilerSummary> {
    let summary: FixtureSummary = serde_json::from_str(raw)?;
    if summary.backend.trim().is_empty() {
        return Err(anyhow!("profiler summary backend cannot be empty"));
    }

    let hotspots = summary
        .hotspots
        .into_iter()
        .map(|hotspot| Hotspot {
            symbol: hotspot.symbol,
            self_ms: hotspot.self_ms,
            total_ms: hotspot.total_ms,
            file: hotspot.file,
        })
        .collect::<Vec<_>>();
    let narrative = summary.narrative.unwrap_or_else(|| {
        let mut parts = Vec::new();
        if !summary.notes.is_empty() {
            parts.push(summary.notes.join("; "));
        }
        if !hotspots.is_empty() {
            parts.push(format!("{} hotspot(s) captured", hotspots.len()));
        }
        if parts.is_empty() {
            "Profiler fixture loaded".into()
        } else {
            parts.join(" | ")
        }
    });

    Ok(ProfilerSummary {
        backend: summary.backend.to_ascii_lowercase(),
        narrative,
        hotspots,
    })
}

pub fn stub_perf_summary() -> ProfilerSummary {
    ProfilerSummary {
        backend: "perf".into(),
        narrative: "perf adapter stub; live integration deferred".into(),
        hotspots: Vec::new(),
    }
}

pub fn stub_wpa_summary() -> ProfilerSummary {
    ProfilerSummary {
        backend: "wpa".into(),
        narrative: "WPA adapter stub; live integration deferred".into(),
        hotspots: Vec::new(),
    }
}

#[derive(Debug, Deserialize)]
struct FixtureSummary {
    backend: String,
    #[serde(default)]
    narrative: Option<String>,
    #[serde(default)]
    hotspots: Vec<FixtureHotspot>,
    #[serde(default)]
    notes: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FixtureHotspot {
    symbol: String,
    #[serde(alias = "self_time_ms", alias = "self_ms")]
    self_ms: f64,
    #[serde(alias = "total_time_ms", alias = "total_ms")]
    total_ms: f64,
    #[serde(default)]
    file: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{stub_perf_summary, summarize_instruments_fixture};

    #[test]
    fn parses_normalized_profiler_fixture() {
        let raw = r#"{"backend":"instruments","narrative":"hotspots found","hotspots":[{"symbol":"compute","self_ms":1.2,"total_ms":3.4,"file":"src/main.rs"}]}"#;
        let summary = summarize_instruments_fixture(raw).unwrap();
        assert_eq!(summary.backend, "instruments");
        assert_eq!(summary.hotspots.len(), 1);
        assert_eq!(stub_perf_summary().backend, "perf");
    }

    #[test]
    fn parses_repo_fixture_shape() {
        let raw = r#"{"backend":"Instruments","hotspots":[{"symbol":"do_work","self_time_ms":12.5,"total_time_ms":42.0,"file":"src/lib.rs","note":"hot path"}],"notes":["fixture"]}"#;
        let summary = summarize_instruments_fixture(raw).unwrap();
        assert_eq!(summary.backend, "instruments");
        assert_eq!(summary.hotspots[0].symbol, "do_work");
        assert!(summary.narrative.contains("fixture"));
    }
}
