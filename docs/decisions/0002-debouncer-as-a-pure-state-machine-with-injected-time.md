# Debouncer as a pure state machine with injected time

Status: accepted (generated, pending human review)

## Context

Restarting a build on every save starts several copies when an editor writes a file in three steps. Debouncing logic that reads the clock and sleeps is slow and flaky to test.

## Decision

The Debouncer receives the time as a Duration in push and poll and never reads a clock. The Watcher feeds it real elapsed time and the Runner applies the busy policy separately (Restart kills and waits before starting). A property test compares the debouncer with a sort-and-split model.

## Consequences

Debounce tests are instant and deterministic and the state machine is easy to reason about. The Watcher owns the only clock access, so integration tests with the real watcher need a generous timeout. Pending paths are capped, so a flood of distinct paths returns a typed error.
