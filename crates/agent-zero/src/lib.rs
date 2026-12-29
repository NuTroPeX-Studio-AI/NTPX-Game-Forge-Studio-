#![forbid(unsafe_code)]

//! Governed, bounded in-process tool execution for Agent Zero's first execution increment.
//!
//! This crate does not spawn operating-system processes or claim worker isolation. Tool adapters
//! are trusted in-process integrations. Every invocation is bound to an immutable validated
//! contract, a running Orchestrator task, and that task's exact predeclared request, then audited
//! by the Autonomy Governor before the adapter is called.

use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use agent_orchestrator::{AgentOrchestrator, OrchestratorError, TaskGraph, TaskState};
use autonomy_governor::{ApprovalContext, GovernanceRuntime, Permission, Request, ScopeKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_TOOL_INPUT_BYTES: usize = 64 * 1024;
pub const MAX_TOOL_OUTPUT_BYTES: usize = 64 * 1024;

/// Caller-supplied work intent. It grants no authority until validated and approved by policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolContractDraft {
    pub id: String,
    pub task_id: String,
    pub tool_id: String,
    pub request: Request,
    pub max_input_bytes: usize,
    pub max_output_bytes: usize,
}

/// Immutable execution contract validated against an Orchestrator's task graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedToolContract {
    id: String,
    task_id: String,
    tool_id: String,
    request: Request,
    max_input_bytes: usize,
    max_output_bytes: usize,
    sha256: String,
}

impl ValidatedToolContract {
    /// Validate the exact tool request, principal, task binding, and resource bounds.
    ///
    /// # Errors
    /// Returns [`ContractError`] when the request is not predeclared or its binding is malformed.
    pub fn new(graph: &TaskGraph, draft: ToolContractDraft) -> Result<Self, ContractError> {
        if !valid_identifier(&draft.id) {
            return Err(ContractError::InvalidIdentifier("contract id"));
        }
        if !valid_identifier(&draft.task_id) {
            return Err(ContractError::InvalidIdentifier("task id"));
        }
        if !valid_identifier(&draft.tool_id) {
            return Err(ContractError::InvalidIdentifier("tool id"));
        }

        let task = graph
            .task(&draft.task_id)
            .ok_or_else(|| ContractError::UnknownTask(draft.task_id.clone()))?;
        let agent = graph
            .agent(&task.assigned_agent)
            .ok_or_else(|| ContractError::UnknownAgent(task.assigned_agent.clone()))?;

        if draft.request.principal != agent.principal {
            return Err(ContractError::PrincipalMismatch);
        }
        if draft.request.permission != Permission::Execute {
            return Err(ContractError::ExecutePermissionRequired);
        }
        if draft.request.scope.kind != ScopeKind::Tool
            || draft.request.scope.resource != draft.tool_id
        {
            return Err(ContractError::ToolScopeMismatch);
        }
        if !task
            .governed_requests
            .iter()
            .any(|request| request == &draft.request)
        {
            return Err(ContractError::RequestNotPredeclared);
        }
        validate_limit(
            "max_input_bytes",
            draft.max_input_bytes,
            MAX_TOOL_INPUT_BYTES,
        )?;
        validate_limit(
            "max_output_bytes",
            draft.max_output_bytes,
            MAX_TOOL_OUTPUT_BYTES,
        )?;

        let encoded = serde_json::to_vec(&draft).map_err(ContractError::Encode)?;
        let sha256 = digest(&encoded);
        Ok(Self {
            id: draft.id,
            task_id: draft.task_id,
            tool_id: draft.tool_id,
            request: draft.request,
            max_input_bytes: draft.max_input_bytes,
            max_output_bytes: draft.max_output_bytes,
            sha256,
        })
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn task_id(&self) -> &str {
        &self.task_id
    }

    #[must_use]
    pub fn tool_id(&self) -> &str {
        &self.tool_id
    }

    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

/// Errors while validating a tool contract.
#[derive(Debug)]
pub enum ContractError {
    InvalidIdentifier(&'static str),
    UnknownTask(String),
    UnknownAgent(String),
    PrincipalMismatch,
    ExecutePermissionRequired,
    ToolScopeMismatch,
    RequestNotPredeclared,
    InvalidLimit {
        field: &'static str,
        value: usize,
        maximum: usize,
    },
    Encode(serde_json::Error),
}

impl fmt::Display for ContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier(field) => {
                write!(formatter, "{field} is not a valid stable identifier")
            }
            Self::UnknownTask(task_id) => write!(formatter, "unknown task '{task_id}'"),
            Self::UnknownAgent(agent_id) => write!(formatter, "unknown agent '{agent_id}'"),
            Self::PrincipalMismatch => write!(
                formatter,
                "tool request principal does not match the assigned agent"
            ),
            Self::ExecutePermissionRequired => {
                write!(formatter, "tool execution requires execute permission")
            }
            Self::ToolScopeMismatch => write!(
                formatter,
                "tool request scope does not exactly match the tool id"
            ),
            Self::RequestNotPredeclared => write!(
                formatter,
                "tool request is not predeclared in the task contract"
            ),
            Self::InvalidLimit {
                field,
                value,
                maximum,
            } => write!(
                formatter,
                "{field} must be between 1 and {maximum} bytes, got {value}"
            ),
            Self::Encode(error) => write!(formatter, "tool contract encoding failed: {error}"),
        }
    }
}

impl Error for ContractError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Encode(error) => Some(error),
            Self::InvalidIdentifier(_)
            | Self::UnknownTask(_)
            | Self::UnknownAgent(_)
            | Self::PrincipalMismatch
            | Self::ExecutePermissionRequired
            | Self::ToolScopeMismatch
            | Self::RequestNotPredeclared
            | Self::InvalidLimit { .. } => None,
        }
    }
}

/// Cooperative cancellation flag shared by the worker host and its in-process adapter.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Limits and cancellation visibility supplied to a trusted tool adapter.
pub struct ToolContext<'a> {
    cancellation: &'a CancellationToken,
    max_output_bytes: usize,
}

impl ToolContext<'_> {
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancellation.is_cancelled()
    }

    #[must_use]
    pub const fn max_output_bytes(&self) -> usize {
        self.max_output_bytes
    }
}

/// Result of an in-process tool operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolFailure {
    Cancelled,
    Failed,
}

/// Trusted, host-registered in-process adapter. Implementations must honor cancellation and
/// `max_output_bytes`; the worker rechecks output size after return.
pub trait ToolAdapter: Send + Sync {
    fn execute(&self, input: &[u8], context: &ToolContext<'_>) -> Result<Vec<u8>, ToolFailure>;
}

/// Host-owned set of trusted adapters. Registration binds implementation identity to the stable
/// tool ID used in Governor scopes; the worker never calls adapter code before authorization.
#[derive(Default)]
pub struct ToolRegistry {
    adapters: BTreeMap<String, Arc<dyn ToolAdapter>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    InvalidToolId,
    DuplicateToolId(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToolId => write!(formatter, "tool registry id is invalid"),
            Self::DuplicateToolId(tool_id) => {
                write!(formatter, "tool '{tool_id}' is already registered")
            }
        }
    }
}

impl Error for RegistryError {}

impl ToolRegistry {
    pub fn register(
        &mut self,
        tool_id: impl Into<String>,
        adapter: Arc<dyn ToolAdapter>,
    ) -> Result<(), RegistryError> {
        let tool_id = tool_id.into();
        if !valid_identifier(&tool_id) {
            return Err(RegistryError::InvalidToolId);
        }
        if self.adapters.contains_key(&tool_id) {
            return Err(RegistryError::DuplicateToolId(tool_id));
        }
        self.adapters.insert(tool_id, adapter);
        Ok(())
    }

    fn get(&self, tool_id: &str) -> Option<&Arc<dyn ToolAdapter>> {
        self.adapters.get(tool_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerStatus {
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "failure", rename_all = "snake_case")]
pub enum WorkerFailure {
    AdapterFailed,
    OutputLimitExceeded { maximum: usize, actual: usize },
}

/// Correlation evidence returned with each governed tool invocation.
///
/// The Governor authorization hash refers to its durable audit record. This worker record is
/// returned to the caller but is not itself persisted or represented as a crash-safe journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionEvidence {
    pub contract_id: String,
    pub task_id: String,
    pub tool_id: String,
    pub contract_sha256: String,
    pub input_sha256: String,
    pub output_sha256: Option<String>,
    pub authorization_audit_sha256: Option<String>,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub status: WorkerStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerReport {
    pub evidence: ExecutionEvidence,
    pub output: Option<Vec<u8>>,
    pub failure: Option<WorkerFailure>,
}

#[derive(Debug)]
pub enum WorkerError {
    Contract(ContractError),
    TaskNotRunning(String),
    UnknownRegisteredTool(String),
    InputLimitExceeded { maximum: usize, actual: usize },
    Orchestrator(OrchestratorError),
}

impl fmt::Display for WorkerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Contract(error) => write!(formatter, "worker contract is invalid: {error}"),
            Self::TaskNotRunning(task_id) => write!(formatter, "task '{task_id}' is not running"),
            Self::UnknownRegisteredTool(tool_id) => {
                write!(
                    formatter,
                    "tool '{tool_id}' is not registered by the worker host"
                )
            }
            Self::InputLimitExceeded { maximum, actual } => write!(
                formatter,
                "tool input exceeds its byte limit: maximum {maximum}, got {actual}"
            ),
            Self::Orchestrator(error) => {
                write!(formatter, "orchestrated tool request failed: {error}")
            }
        }
    }
}

impl Error for WorkerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Contract(error) => Some(error),
            Self::Orchestrator(error) => Some(error),
            Self::TaskNotRunning(_)
            | Self::UnknownRegisteredTool(_)
            | Self::InputLimitExceeded { .. } => None,
        }
    }
}

impl From<ContractError> for WorkerError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}

impl From<OrchestratorError> for WorkerError {
    fn from(error: OrchestratorError) -> Self {
        Self::Orchestrator(error)
    }
}

/// Synchronous first-increment worker; it does not spawn or isolate an OS process.
pub struct ToolWorker;

impl ToolWorker {
    /// Execute an exact predeclared tool request through the Orchestrator and Governor.
    ///
    /// Cancellation is cooperative. Input is rejected before authorization when it exceeds its
    /// contract. Output limits are passed to the adapter and rechecked after it returns; this is
    /// not a hard memory, CPU, or wall-clock sandbox.
    ///
    /// # Errors
    /// Returns [`WorkerError`] for invalid bindings, resource limits, inactive tasks, or denied
    /// governed requests. Adapter failure/cancellation/oversized output are reported in the result.
    pub fn execute(
        orchestrator: &mut AgentOrchestrator,
        governor: &GovernanceRuntime<'_>,
        contract: &ValidatedToolContract,
        registry: &ToolRegistry,
        input: &[u8],
        cancellation: &CancellationToken,
        approval: Option<ApprovalContext<'_>>,
    ) -> Result<WorkerReport, WorkerError> {
        if input.len() > contract.max_input_bytes {
            return Err(WorkerError::InputLimitExceeded {
                maximum: contract.max_input_bytes,
                actual: input.len(),
            });
        }
        let adapter = registry
            .get(&contract.tool_id)
            .ok_or_else(|| WorkerError::UnknownRegisteredTool(contract.tool_id.clone()))?;

        let input_sha256 = digest(input);
        if cancellation.is_cancelled() {
            return Ok(report(
                contract,
                input_sha256,
                input.len(),
                WorkerStatus::Cancelled,
                None,
                None,
                None,
            ));
        }
        if orchestrator.state(&contract.task_id) != Some(TaskState::Running) {
            return Err(WorkerError::TaskNotRunning(contract.task_id.clone()));
        }

        let permit = orchestrator.authorize_governed_request(
            governor,
            &contract.task_id,
            &contract.request,
            approval,
        )?;
        let authorization_hash = permit.audit_entry.hash;
        if cancellation.is_cancelled() {
            return Ok(report(
                contract,
                input_sha256,
                input.len(),
                WorkerStatus::Cancelled,
                None,
                None,
                Some(authorization_hash),
            ));
        }

        let context = ToolContext {
            cancellation,
            max_output_bytes: contract.max_output_bytes,
        };
        let (status, output, failure, output_bytes) = match adapter.execute(input, &context) {
            Err(ToolFailure::Cancelled) => (WorkerStatus::Cancelled, None, None, 0),
            Err(ToolFailure::Failed) => (
                WorkerStatus::Failed,
                None,
                Some(WorkerFailure::AdapterFailed),
                0,
            ),
            Ok(output) if cancellation.is_cancelled() => {
                (WorkerStatus::Cancelled, None, None, output.len())
            }
            Ok(output) if output.len() > contract.max_output_bytes => {
                let output_bytes = output.len();
                (
                    WorkerStatus::Failed,
                    None,
                    Some(WorkerFailure::OutputLimitExceeded {
                        maximum: contract.max_output_bytes,
                        actual: output_bytes,
                    }),
                    output_bytes,
                )
            }
            Ok(output) => {
                let output_bytes = output.len();
                (WorkerStatus::Completed, Some(output), None, output_bytes)
            }
        };
        let output_sha256 = output.as_deref().map(digest);

        let mut report = report(
            contract,
            input_sha256,
            input.len(),
            status,
            output_sha256,
            Some(authorization_hash),
            output,
        );
        report.failure = failure;
        report.evidence.output_bytes = output_bytes;
        Ok(report)
    }
}

fn report(
    contract: &ValidatedToolContract,
    input_sha256: String,
    input_bytes: usize,
    status: WorkerStatus,
    output_sha256: Option<String>,
    authorization_audit_sha256: Option<String>,
    output: Option<Vec<u8>>,
) -> WorkerReport {
    let output_bytes = output.as_ref().map_or(0, Vec::len);
    WorkerReport {
        evidence: ExecutionEvidence {
            contract_id: contract.id.clone(),
            task_id: contract.task_id.clone(),
            tool_id: contract.tool_id.clone(),
            contract_sha256: contract.sha256.clone(),
            input_sha256,
            output_sha256,
            authorization_audit_sha256,
            input_bytes,
            output_bytes,
            status,
        },
        output,
        failure: None,
    }
}

fn validate_limit(field: &'static str, value: usize, maximum: usize) -> Result<(), ContractError> {
    if value == 0 || value > maximum {
        return Err(ContractError::InvalidLimit {
            field,
            value,
            maximum,
        });
    }
    Ok(())
}

fn valid_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && value.len() <= 64
        && characters.all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '.' | '_' | '-')
        })
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeSet,
        fs,
        path::PathBuf,
        process,
        sync::{
            atomic::{AtomicU64, AtomicUsize, Ordering},
            Arc,
        },
    };

    use agent_orchestrator::{AgentContract, DispatchOutcome, TaskContract};
    use autonomy_governor::{
        ApprovalRequirement, AuditLog, Grant, Policy, Principal, PrincipalId, RiskLevel, Scope,
    };
    use model_router::{
        LocalProviderAdapter, ModelCapability, ModelDescriptor, PrivacyConstraint, ProviderClass,
        RoutingPolicy, RoutingRequest,
    };

    use super::*;

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

    struct TestAudit(PathBuf);

    impl TestAudit {
        fn new() -> Self {
            let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!("agent-zero-test-{}-{id}.jsonl", process::id())))
        }

        fn log(&self) -> AuditLog {
            AuditLog::new(&self.0)
        }
    }

    impl Drop for TestAudit {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
            let mut lock_path = self.0.as_os_str().to_os_string();
            lock_path.push(".lock");
            let _ = fs::remove_file(PathBuf::from(lock_path));
        }
    }

    #[derive(Default)]
    struct EchoTool {
        calls: Arc<AtomicUsize>,
        cancellation: Option<CancellationToken>,
        output: Option<Vec<u8>>,
    }

    impl ToolAdapter for EchoTool {
        fn execute(&self, input: &[u8], context: &ToolContext<'_>) -> Result<Vec<u8>, ToolFailure> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if let Some(cancellation) = &self.cancellation {
                cancellation.cancel();
            }
            if context.is_cancelled() {
                return Err(ToolFailure::Cancelled);
            }
            Ok(self.output.clone().unwrap_or_else(|| input.to_vec()))
        }
    }

    fn registered_tool(tool: EchoTool) -> (ToolRegistry, Arc<AtomicUsize>) {
        let calls = Arc::clone(&tool.calls);
        let mut registry = ToolRegistry::default();
        registry
            .register("test.echo", Arc::new(tool))
            .expect("test tool id is valid and unique");
        (registry, calls)
    }

    struct Harness {
        orchestrator: AgentOrchestrator,
        contract: ValidatedToolContract,
        policy: Policy,
        audit: TestAudit,
        request: Request,
    }

    fn harness(allow_execute: bool, max_output_bytes: usize) -> Harness {
        let principal = PrincipalId("agent.test".to_owned());
        let request = Request {
            principal: principal.clone(),
            permission: Permission::Execute,
            scope: Scope {
                kind: ScopeKind::Tool,
                resource: "test.echo".to_owned(),
            },
            risk: RiskLevel::Low,
        };
        let graph = TaskGraph::new(
            vec![AgentContract {
                id: "agent-1".to_owned(),
                principal: principal.clone(),
                role: "worker".to_owned(),
                skills: BTreeSet::new(),
                max_parallel_tasks: 1,
            }],
            vec![TaskContract {
                id: "task-1".to_owned(),
                objective: "Run the contracted echo tool".to_owned(),
                dependencies: BTreeSet::new(),
                required_skills: BTreeSet::new(),
                assigned_agent: "agent-1".to_owned(),
                routing_request: RoutingRequest {
                    request_id: "route-1".to_owned(),
                    required_capabilities: BTreeSet::<ModelCapability>::new(),
                    required_context_tokens: 1,
                    required_output_tokens: 1,
                    expected_input_tokens: 1,
                    expected_output_tokens: 1,
                    privacy: PrivacyConstraint::LocalOnly,
                    max_estimated_cost_microusd: None,
                    max_expected_latency_ms: None,
                    min_reliability_basis_points: None,
                },
                routing_policy: RoutingPolicy::default(),
                max_attempts: 1,
                governed_requests: vec![request.clone()],
            }],
        )
        .expect("test task graph is valid");

        let catalog = LocalProviderAdapter::new(
            "local",
            vec![ModelDescriptor {
                provider_id: "local".to_owned(),
                model_id: "test-model".to_owned(),
                provider_class: ProviderClass::Local,
                capabilities: BTreeSet::new(),
                context_window_tokens: 16,
                max_output_tokens: 16,
                expected_latency_ms: 1,
                input_cost_microusd_per_million_tokens: 0,
                output_cost_microusd_per_million_tokens: 0,
                reliability_basis_points: 10_000,
            }],
        )
        .expect("local test catalog is valid");
        let mut orchestrator = AgentOrchestrator::new(graph.clone());
        assert!(matches!(
            orchestrator.dispatch_next(&[&catalog]),
            Ok(Some(DispatchOutcome::Selected { .. }))
        ));

        let contract = ValidatedToolContract::new(
            &graph,
            ToolContractDraft {
                id: "contract-1".to_owned(),
                task_id: "task-1".to_owned(),
                tool_id: "test.echo".to_owned(),
                request: request.clone(),
                max_input_bytes: 32,
                max_output_bytes,
            },
        )
        .expect("test worker contract is valid");

        let policy = Policy {
            principals: vec![Principal {
                id: principal.clone(),
                role: "worker".to_owned(),
            }],
            grants: if allow_execute {
                vec![Grant {
                    principal,
                    permission: Permission::Execute,
                    scope: request.scope.clone(),
                    approval: ApprovalRequirement::None,
                }]
            } else {
                Vec::new()
            },
        };

        Harness {
            orchestrator,
            contract,
            policy,
            audit: TestAudit::new(),
            request,
        }
    }

    #[test]
    fn exact_running_task_request_runs_under_governor_and_returns_hash_evidence() {
        let mut harness = harness(true, 32);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let (registry, calls) = registered_tool(EchoTool::default());
        let token = CancellationToken::default();
        let report = ToolWorker::execute(
            &mut harness.orchestrator,
            &runtime,
            &harness.contract,
            &registry,
            b"bounded input",
            &token,
            None,
        )
        .expect("granted tool call succeeds");

        assert_eq!(report.evidence.status, WorkerStatus::Completed);
        assert_eq!(report.output.as_deref(), Some(&b"bounded input"[..]));
        assert_eq!(report.evidence.input_bytes, 13);
        assert_eq!(report.evidence.output_bytes, 13);
        assert!(report.evidence.authorization_audit_sha256.is_some());
        assert!(report.evidence.output_sha256.is_some());
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(harness.orchestrator.evidence("task-1").len(), 1);
    }

    #[test]
    fn governor_denial_does_not_invoke_tool_adapter() {
        let mut harness = harness(false, 32);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let (registry, calls) = registered_tool(EchoTool::default());

        assert!(ToolWorker::execute(
            &mut harness.orchestrator,
            &runtime,
            &harness.contract,
            &registry,
            b"no authority",
            &CancellationToken::default(),
            None,
        )
        .is_err());
        assert_eq!(calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn pre_cancelled_worker_does_not_request_authority_or_invoke_adapter() {
        let mut harness = harness(true, 32);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let (registry, calls) = registered_tool(EchoTool::default());
        let token = CancellationToken::default();
        token.cancel();

        let report = ToolWorker::execute(
            &mut harness.orchestrator,
            &runtime,
            &harness.contract,
            &registry,
            b"cancelled",
            &token,
            None,
        )
        .expect("cancellation returns a lifecycle report");

        assert_eq!(report.evidence.status, WorkerStatus::Cancelled);
        assert!(report.evidence.authorization_audit_sha256.is_none());
        assert!(harness.orchestrator.evidence("task-1").is_empty());
        assert_eq!(calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn adapter_can_cooperatively_cancel_a_running_invocation() {
        let mut harness = harness(true, 32);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let token = CancellationToken::default();
        let (registry, calls) = registered_tool(EchoTool {
            calls: Arc::default(),
            cancellation: Some(token.clone()),
            output: None,
        });

        let report = ToolWorker::execute(
            &mut harness.orchestrator,
            &runtime,
            &harness.contract,
            &registry,
            b"cancel while running",
            &token,
            None,
        )
        .expect("cooperative cancellation returns a lifecycle report");

        assert_eq!(report.evidence.status, WorkerStatus::Cancelled);
        assert!(report.output.is_none());
        assert!(report.evidence.authorization_audit_sha256.is_some());
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn contract_rejects_unbounded_limits_and_unpredeclared_tool_requests() {
        let mut harness = harness(true, 32);
        let graph = harness.orchestrator.graph();
        let mut draft = ToolContractDraft {
            id: "contract-2".to_owned(),
            task_id: "task-1".to_owned(),
            tool_id: "test.echo".to_owned(),
            request: harness.request.clone(),
            max_input_bytes: MAX_TOOL_INPUT_BYTES + 1,
            max_output_bytes: 32,
        };
        assert!(matches!(
            ValidatedToolContract::new(graph, draft.clone()),
            Err(ContractError::InvalidLimit { .. })
        ));

        draft.max_input_bytes = 32;
        draft.tool_id = "test.other".to_owned();
        assert!(matches!(
            ValidatedToolContract::new(graph, draft.clone()),
            Err(ContractError::ToolScopeMismatch)
        ));

        draft.tool_id = "test.echo".to_owned();
        draft.request.risk = RiskLevel::Elevated;
        assert!(matches!(
            ValidatedToolContract::new(graph, draft),
            Err(ContractError::RequestNotPredeclared)
        ));
    }

    #[test]
    fn worker_rejects_input_over_limit_before_governor_authorization() {
        let mut harness = harness(true, 32);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let (registry, calls) = registered_tool(EchoTool::default());
        let mut draft = ToolContractDraft {
            id: "contract-short".to_owned(),
            task_id: "task-1".to_owned(),
            tool_id: "test.echo".to_owned(),
            request: harness.request.clone(),
            max_input_bytes: 4,
            max_output_bytes: 32,
        };
        let contract = ValidatedToolContract::new(harness.orchestrator.graph(), draft.clone())
            .expect("contract is valid");

        assert!(matches!(
            ToolWorker::execute(
                &mut harness.orchestrator,
                &runtime,
                &contract,
                &registry,
                b"12345",
                &CancellationToken::default(),
                None,
            ),
            Err(WorkerError::InputLimitExceeded { .. })
        ));
        assert!(harness.orchestrator.evidence("task-1").is_empty());
        assert_eq!(calls.load(Ordering::Relaxed), 0);

        draft.max_input_bytes = 0;
        assert!(matches!(
            ValidatedToolContract::new(harness.orchestrator.graph(), draft),
            Err(ContractError::InvalidLimit { .. })
        ));
    }

    #[test]
    fn oversized_output_is_reported_without_returning_the_payload() {
        let mut harness = harness(true, 4);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let (registry, _) = registered_tool(EchoTool {
            calls: Arc::default(),
            cancellation: None,
            output: Some(vec![b'x'; 5]),
        });

        let report = ToolWorker::execute(
            &mut harness.orchestrator,
            &runtime,
            &harness.contract,
            &registry,
            b"input",
            &CancellationToken::default(),
            None,
        )
        .expect("oversized tool result is reported");

        assert_eq!(report.evidence.status, WorkerStatus::Failed);
        assert!(report.output.is_none());
        assert_eq!(report.evidence.output_bytes, 5);
        assert_eq!(
            report.failure,
            Some(WorkerFailure::OutputLimitExceeded {
                maximum: 4,
                actual: 5
            })
        );
    }

    #[test]
    fn task_must_be_running_before_governed_execution() {
        let mut harness = harness(true, 32);
        let graph = harness.orchestrator.graph().clone();
        let mut pending = AgentOrchestrator::new(graph);
        let audit = harness.audit.log();
        let runtime = GovernanceRuntime::new(&harness.policy, &audit);
        let (registry, calls) = registered_tool(EchoTool::default());

        assert!(matches!(
            ToolWorker::execute(
                &mut pending,
                &runtime,
                &harness.contract,
                &registry,
                b"not dispatched",
                &CancellationToken::default(),
                None,
            ),
            Err(WorkerError::TaskNotRunning(task_id)) if task_id == "task-1"
        ));
        assert_eq!(calls.load(Ordering::Relaxed), 0);
    }
}
