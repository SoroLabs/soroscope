use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const GAS_GOLFING_SCHEMA_VERSION: &str = "1.0.0";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum RuleSeverity {
    Info,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum RuleConfidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuleMetadata {
    pub id: &'static str, // e.g. "GG001"
    pub title: &'static str,
    pub severity: RuleSeverity,
    pub confidence: RuleConfidence,
    pub rationale: &'static str,
    pub fix_suggestion: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FindingLocation {
    pub section: String,
    pub offset: usize,
    pub symbol: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GasGolfingFinding {
    pub rule_id: String,
    pub title: String,
    pub severity: RuleSeverity,
    pub confidence: RuleConfidence,
    pub rationale: String,
    pub fix_suggestion: String,
    pub estimated_savings_stroops: Option<u64>,
    pub location: FindingLocation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct FindingsSummary {
    pub total: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub info: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GasGolfingReport {
    pub schema_version: String,
    pub ruleset_version: String,
    pub findings: Vec<GasGolfingFinding>,
    pub summary: FindingsSummary,
}

pub type RuleEvaluator = fn(&[u8]) -> Vec<FindingLocation>;

#[derive(Clone, Copy)]
pub struct RegisteredRule {
    pub meta: RuleMetadata,
    pub evaluate: RuleEvaluator,
}

#[derive(Default)]
pub struct RuleRegistry {
    rules: BTreeMap<&'static str, RegisteredRule>,
}

impl RuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, rule: RegisteredRule) {
        self.rules.insert(rule.meta.id, rule);
    }

    pub fn metadata(&self) -> Vec<RuleMetadata> {
        self.rules.values().map(|r| r.meta.clone()).collect()
    }

    pub fn analyze(&self, wasm_bytes: &[u8], ruleset_version: &str) -> GasGolfingReport {
        let mut findings = Vec::new();

        for rule in self.rules.values() {
            let mut locations = (rule.evaluate)(wasm_bytes);
            locations.sort_by(|a, b| {
                a.offset
                    .cmp(&b.offset)
                    .then_with(|| a.section.cmp(&b.section))
                    .then_with(|| a.symbol.cmp(&b.symbol))
            });
            locations.dedup_by(|a, b| {
                a.offset == b.offset && a.section == b.section && a.symbol == b.symbol
            });

            for loc in locations {
                findings.push(GasGolfingFinding {
                    rule_id: rule.meta.id.to_string(),
                    title: rule.meta.title.to_string(),
                    severity: rule.meta.severity,
                    confidence: rule.meta.confidence,
                    rationale: rule.meta.rationale.to_string(),
                    fix_suggestion: rule.meta.fix_suggestion.to_string(),
                    estimated_savings_stroops: None,
                    location: loc,
                });
            }
        }

        // High severity first, then deterministic tie-breakers.
        findings.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.rule_id.cmp(&b.rule_id))
                .then_with(|| a.location.offset.cmp(&b.location.offset))
                .then_with(|| a.location.section.cmp(&b.location.section))
        });

        let mut summary = FindingsSummary {
            total: findings.len(),
            ..FindingsSummary::default()
        };
        for f in &findings {
            match f.severity {
                RuleSeverity::High => summary.high += 1,
                RuleSeverity::Medium => summary.medium += 1,
                RuleSeverity::Low => summary.low += 1,
                RuleSeverity::Info => summary.info += 1,
            }
        }

        GasGolfingReport {
            schema_version: GAS_GOLFING_SCHEMA_VERSION.to_string(),
            ruleset_version: ruleset_version.to_string(),
            findings,
            summary,
        }
    }
}