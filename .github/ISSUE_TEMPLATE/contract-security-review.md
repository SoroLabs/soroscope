---
name: Contract Security Review
about: Request a security review for a smart contract change or audit
title: "[Security Review] "
labels: security, contracts
assignees: ""
---

## Summary

<!-- Briefly describe the contract change or audit scope. -->

## Scope

- Contracts / files in scope:
- Related PR(s) / issue(s):
- Network(s) / environment(s):

## Checklist

Complete the [contract security checklist](../../docs/contract-security-checklist.md) and paste the results below.

### Authorization & Access Control
- [ ] All privileged functions are gated by explicit auth checks
- [ ] Role/admin changes are validated and emit events
- [ ] No missing or overly broad permissions

### Arithmetic
- [ ] Checked arithmetic used; no silent overflow/underflow
- [ ] Division/precision and rounding behavior reviewed
- [ ] Unit/scale conversions verified

### Reentrancy-like Flows
- [ ] External calls follow checks-effects-interactions
- [ ] Reentrancy guards applied where needed
- [ ] Cross-contract call ordering reviewed

### Storage
- [ ] Storage layout changes are backward compatible
- [ ] Initialization and default values reviewed
- [ ] No unintended storage collisions

### Events
- [ ] State-changing operations emit appropriate events
- [ ] Event parameters are accurate and indexed where useful

### Upgrades
- [ ] Upgrade path and storage compatibility verified
- [ ] Initializer/reinitializer protections in place
- [ ] Rollback/migration plan documented

### Test Expectations
- [ ] Unit tests cover happy paths and failure cases
- [ ] Access control and edge cases tested
- [ ] Reentrancy/upgrade scenarios tested where applicable

## Findings

<!-- List any issues, risks, or open questions. -->

## Sign-off

- [ ] Checklist completed
- [ ] Tests passing
- [ ] Ready for security review
</｜｜DSML｜｜ parameter>
</｜｜DSML｜｜ invoke>
</｜｜DSML｜｜ calls>