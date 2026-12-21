#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rule_hit(_: &[u8]) -> Vec<FindingLocation> {
        vec![
            FindingLocation {
                section: "custom".into(),
                offset: 42,
                symbol: Some("dup_read".into()),
            },
            FindingLocation {
                section: "custom".into(),
                offset: 42,
                symbol: Some("dup_read".into()),
            },
        ]
    }

    #[test]
    fn report_is_deterministic_and_matches_schema_shape() {
        let mut reg = RuleRegistry::new();
        reg.register(RegisteredRule {
            meta: RuleMetadata {
                id: "GG001",
                title: "Duplicate storage read",
                severity: RuleSeverity::Medium,
                confidence: RuleConfidence::High,
                rationale: "Repeated ledger reads inflate CPU/rent footprints.",
                fix_suggestion: "Cache the value in a local variable per invocation.",
            },
            evaluate: sample_rule_hit,
        });

        let r1 = reg.analyze(b"\0asm\x01\x00\x00\x00", "2026.12");
        let r2 = reg.analyze(b"\0asm\x01\x00\x00\x00", "2026.12");

        assert_eq!(r1, r2);
        assert_eq!(r1.schema_version, GAS_GOLFING_SCHEMA_VERSION);
        assert_eq!(r1.findings.len(), 1);
        assert_eq!(r1.summary.medium, 1);

        let json_val: serde_json::Value = serde_json::to_value(&r1).unwrap();
        assert_eq!(json_val["schema_version"], "1.0.0");
        assert!(json_val["findings"][0]["rule_id"].is_string());
        assert!(json_val["summary"]["total"].is_number());
    }
}