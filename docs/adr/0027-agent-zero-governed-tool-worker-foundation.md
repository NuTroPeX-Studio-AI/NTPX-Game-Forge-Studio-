# ADR 0027: Governed in-process Agent Zero tool worker foundation

## Status

Accepted as a bounded Phase 07 foundation; not a Phase 07 completion claim.

## Context

Phase 07 calls for isolated workers, immutable process/tool contracts, lifecycle and cancellation,
resource limits, evidence capture, and Governor-governed tool/process execution. The verified
Autonomy Governor authorizes exact requests and durably audits decisions; the Orchestrator binds
requests to immutable task contracts and only authorizes them while tasks are running.

## Decision

Add `agent-zero` with a validated tool contract bound to a `TaskGraph` task's assigned principal,
exact predeclared `Tool`/`Execute` request, and bounded input/output sizes. A synchronous worker
checks the task lifecycle and delegates authorization to
`AgentOrchestrator::authorize_governed_request`, which in turn uses the existing
`GovernanceRuntime`. Only after that succeeds does it invoke the matching host-supplied tool
adapter. It returns hashes and status evidence correlated to the Governor audit entry without
persisting payload bytes in a new log.

Cancellation is cooperative through a shared token. Input is rejected before authorization when
over budget; output is passed a maximum and checked again after adapter return. The contract has
fixed 64 KiB ceilings and cannot raise them.

## Consequences and limits

- The worker is an in-process adapter runner, not an isolated OS process or sandbox. Host-provided
  adapters are trusted code and must cooperate with cancellation and output budgets.
- Post-return output checking does not hard-bound adapter memory use, CPU time, or wall-clock time.
- Worker reports are returned to the caller, not durably journaled; the Governor's audit remains
  the durable authorization record.
- No command-line parser, arbitrary process invocation, network, credential, repository, engine,
  publishing, signing, or release operation is added.
- Phase 07 remains incomplete until process isolation, explicit process launch contracts, hard
  lifecycle/resource enforcement, durable execution evidence, and governed external execution
  are implemented and verified.
