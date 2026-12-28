from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class DatabaseOperationKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    DATABASE_OPERATION_UNSPECIFIED: _ClassVar[DatabaseOperationKind]
    DATABASE_QUERY: _ClassVar[DatabaseOperationKind]
    DATABASE_EXECUTE: _ClassVar[DatabaseOperationKind]

class DatabaseTlsMode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    DATABASE_TLS_UNSPECIFIED: _ClassVar[DatabaseTlsMode]
    DATABASE_TLS_VERIFY_FULL: _ClassVar[DatabaseTlsMode]
    DATABASE_TLS_DEVELOPMENT_PLAINTEXT: _ClassVar[DatabaseTlsMode]

class EgressCeiling(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EGRESS_CEILING_UNSPECIFIED: _ClassVar[EgressCeiling]
    EGRESS_CEILING_PUBLIC: _ClassVar[EgressCeiling]
    EGRESS_CEILING_INTERNAL: _ClassVar[EgressCeiling]
    EGRESS_CEILING_PII: _ClassVar[EgressCeiling]

class LakeRestAuth(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    LAKE_REST_AUTH_UNSPECIFIED: _ClassVar[LakeRestAuth]
    LAKE_REST_AUTH_OAUTH2: _ClassVar[LakeRestAuth]
    LAKE_REST_AUTH_BEARER: _ClassVar[LakeRestAuth]
    LAKE_REST_AUTH_SIGV4: _ClassVar[LakeRestAuth]

class LakeConditionalCreate(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    LAKE_CONDITIONAL_CREATE_UNKNOWN: _ClassVar[LakeConditionalCreate]
    LAKE_CONDITIONAL_CREATE_SUPPORTED: _ClassVar[LakeConditionalCreate]
    LAKE_CONDITIONAL_CREATE_UNSUPPORTED: _ClassVar[LakeConditionalCreate]

class StepLogLevel(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    STEP_LOG_LEVEL_UNSPECIFIED: _ClassVar[StepLogLevel]
    STEP_LOG_LEVEL_TRACE: _ClassVar[StepLogLevel]
    STEP_LOG_LEVEL_DEBUG: _ClassVar[StepLogLevel]
    STEP_LOG_LEVEL_INFO: _ClassVar[StepLogLevel]
    STEP_LOG_LEVEL_WARN: _ClassVar[StepLogLevel]
    STEP_LOG_LEVEL_ERROR: _ClassVar[StepLogLevel]

class StepLogVerdict(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    STEP_LOG_VERDICT_UNSPECIFIED: _ClassVar[StepLogVerdict]
    STEP_LOG_VERDICT_CONTINUE: _ClassVar[StepLogVerdict]
    STEP_LOG_VERDICT_FINAL_ONLY: _ClassVar[StepLogVerdict]
    STEP_LOG_VERDICT_STOP_ATTEMPT: _ClassVar[StepLogVerdict]
    STEP_LOG_VERDICT_STOP_CAPTURE: _ClassVar[StepLogVerdict]
    STEP_LOG_VERDICT_RETRY_LATER: _ClassVar[StepLogVerdict]

class StepLogStopReason(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    STEP_LOG_STOP_REASON_UNSPECIFIED: _ClassVar[StepLogStopReason]
    STEP_LOG_STOP_REASON_FINAL_RECORDED: _ClassVar[StepLogStopReason]
    STEP_LOG_STOP_REASON_LEASE: _ClassVar[StepLogStopReason]
    STEP_LOG_STOP_REASON_AUTHORITY: _ClassVar[StepLogStopReason]
    STEP_LOG_STOP_REASON_REMOVED: _ClassVar[StepLogStopReason]
    STEP_LOG_STOP_REASON_CAPTURE_OFF: _ClassVar[StepLogStopReason]
    STEP_LOG_STOP_REASON_SESSION: _ClassVar[StepLogStopReason]

class AiProviderKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    AI_PROVIDER_UNSPECIFIED: _ClassVar[AiProviderKind]
    AI_PROVIDER_ANTHROPIC: _ClassVar[AiProviderKind]
    AI_PROVIDER_OPENAI_COMPATIBLE: _ClassVar[AiProviderKind]
    AI_PROVIDER_AWS_BEDROCK: _ClassVar[AiProviderKind]
    AI_PROVIDER_AZURE_OPENAI: _ClassVar[AiProviderKind]

class AiTaskKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    AI_TASK_UNSPECIFIED: _ClassVar[AiTaskKind]
    AI_TASK_MODEL_CALL: _ClassVar[AiTaskKind]
    AI_TASK_PROBE: _ClassVar[AiTaskKind]
    AI_TASK_MCP_CALL: _ClassVar[AiTaskKind]
    AI_TASK_MCP_REFRESH: _ClassVar[AiTaskKind]
DATABASE_OPERATION_UNSPECIFIED: DatabaseOperationKind
DATABASE_QUERY: DatabaseOperationKind
DATABASE_EXECUTE: DatabaseOperationKind
DATABASE_TLS_UNSPECIFIED: DatabaseTlsMode
DATABASE_TLS_VERIFY_FULL: DatabaseTlsMode
DATABASE_TLS_DEVELOPMENT_PLAINTEXT: DatabaseTlsMode
EGRESS_CEILING_UNSPECIFIED: EgressCeiling
EGRESS_CEILING_PUBLIC: EgressCeiling
EGRESS_CEILING_INTERNAL: EgressCeiling
EGRESS_CEILING_PII: EgressCeiling
LAKE_REST_AUTH_UNSPECIFIED: LakeRestAuth
LAKE_REST_AUTH_OAUTH2: LakeRestAuth
LAKE_REST_AUTH_BEARER: LakeRestAuth
LAKE_REST_AUTH_SIGV4: LakeRestAuth
LAKE_CONDITIONAL_CREATE_UNKNOWN: LakeConditionalCreate
LAKE_CONDITIONAL_CREATE_SUPPORTED: LakeConditionalCreate
LAKE_CONDITIONAL_CREATE_UNSUPPORTED: LakeConditionalCreate
STEP_LOG_LEVEL_UNSPECIFIED: StepLogLevel
STEP_LOG_LEVEL_TRACE: StepLogLevel
STEP_LOG_LEVEL_DEBUG: StepLogLevel
STEP_LOG_LEVEL_INFO: StepLogLevel
STEP_LOG_LEVEL_WARN: StepLogLevel
STEP_LOG_LEVEL_ERROR: StepLogLevel
STEP_LOG_VERDICT_UNSPECIFIED: StepLogVerdict
STEP_LOG_VERDICT_CONTINUE: StepLogVerdict
STEP_LOG_VERDICT_FINAL_ONLY: StepLogVerdict
STEP_LOG_VERDICT_STOP_ATTEMPT: StepLogVerdict
STEP_LOG_VERDICT_STOP_CAPTURE: StepLogVerdict
STEP_LOG_VERDICT_RETRY_LATER: StepLogVerdict
STEP_LOG_STOP_REASON_UNSPECIFIED: StepLogStopReason
STEP_LOG_STOP_REASON_FINAL_RECORDED: StepLogStopReason
STEP_LOG_STOP_REASON_LEASE: StepLogStopReason
STEP_LOG_STOP_REASON_AUTHORITY: StepLogStopReason
STEP_LOG_STOP_REASON_REMOVED: StepLogStopReason
STEP_LOG_STOP_REASON_CAPTURE_OFF: StepLogStopReason
STEP_LOG_STOP_REASON_SESSION: StepLogStopReason
AI_PROVIDER_UNSPECIFIED: AiProviderKind
AI_PROVIDER_ANTHROPIC: AiProviderKind
AI_PROVIDER_OPENAI_COMPATIBLE: AiProviderKind
AI_PROVIDER_AWS_BEDROCK: AiProviderKind
AI_PROVIDER_AZURE_OPENAI: AiProviderKind
AI_TASK_UNSPECIFIED: AiTaskKind
AI_TASK_MODEL_CALL: AiTaskKind
AI_TASK_PROBE: AiTaskKind
AI_TASK_MCP_CALL: AiTaskKind
AI_TASK_MCP_REFRESH: AiTaskKind

class WorkerCapabilities(_message.Message):
    __slots__ = ("languages", "activities", "pools", "max_inflight", "protocol_version")
    LANGUAGES_FIELD_NUMBER: _ClassVar[int]
    ACTIVITIES_FIELD_NUMBER: _ClassVar[int]
    POOLS_FIELD_NUMBER: _ClassVar[int]
    MAX_INFLIGHT_FIELD_NUMBER: _ClassVar[int]
    PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    languages: _containers.RepeatedScalarFieldContainer[str]
    activities: _containers.RepeatedScalarFieldContainer[str]
    pools: _containers.RepeatedScalarFieldContainer[str]
    max_inflight: int
    protocol_version: str
    def __init__(self, languages: _Optional[_Iterable[str]] = ..., activities: _Optional[_Iterable[str]] = ..., pools: _Optional[_Iterable[str]] = ..., max_inflight: _Optional[int] = ..., protocol_version: _Optional[str] = ...) -> None: ...

class RegisterWorkerRequest(_message.Message):
    __slots__ = ("worker_name", "namespace", "capabilities")
    WORKER_NAME_FIELD_NUMBER: _ClassVar[int]
    NAMESPACE_FIELD_NUMBER: _ClassVar[int]
    CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    worker_name: str
    namespace: str
    capabilities: WorkerCapabilities
    def __init__(self, worker_name: _Optional[str] = ..., namespace: _Optional[str] = ..., capabilities: _Optional[_Union[WorkerCapabilities, _Mapping]] = ...) -> None: ...

class RegisterWorkerResponse(_message.Message):
    __slots__ = ("worker_id", "session_token", "accepted_protocol_version", "step_logs")
    WORKER_ID_FIELD_NUMBER: _ClassVar[int]
    SESSION_TOKEN_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    STEP_LOGS_FIELD_NUMBER: _ClassVar[int]
    worker_id: str
    session_token: str
    accepted_protocol_version: str
    step_logs: StepLogPolicy
    def __init__(self, worker_id: _Optional[str] = ..., session_token: _Optional[str] = ..., accepted_protocol_version: _Optional[str] = ..., step_logs: _Optional[_Union[StepLogPolicy, _Mapping]] = ...) -> None: ...

class PollTasksRequest(_message.Message):
    __slots__ = ("worker_id", "session_token", "max_tasks")
    WORKER_ID_FIELD_NUMBER: _ClassVar[int]
    SESSION_TOKEN_FIELD_NUMBER: _ClassVar[int]
    MAX_TASKS_FIELD_NUMBER: _ClassVar[int]
    worker_id: str
    session_token: str
    max_tasks: int
    def __init__(self, worker_id: _Optional[str] = ..., session_token: _Optional[str] = ..., max_tasks: _Optional[int] = ...) -> None: ...

class ScopePathSegment(_message.Message):
    __slots__ = ("scope_node_id", "iteration_index")
    SCOPE_NODE_ID_FIELD_NUMBER: _ClassVar[int]
    ITERATION_INDEX_FIELD_NUMBER: _ClassVar[int]
    scope_node_id: str
    iteration_index: int
    def __init__(self, scope_node_id: _Optional[str] = ..., iteration_index: _Optional[int] = ...) -> None: ...

class ExecutionInstanceIdentity(_message.Message):
    __slots__ = ("instance_path", "definition_node_id")
    INSTANCE_PATH_FIELD_NUMBER: _ClassVar[int]
    DEFINITION_NODE_ID_FIELD_NUMBER: _ClassVar[int]
    instance_path: _containers.RepeatedCompositeFieldContainer[ScopePathSegment]
    definition_node_id: str
    def __init__(self, instance_path: _Optional[_Iterable[_Union[ScopePathSegment, _Mapping]]] = ..., definition_node_id: _Optional[str] = ...) -> None: ...

class TaskLease(_message.Message):
    __slots__ = ("task_id", "run_id", "step_id", "attempt", "generation", "lease_token", "expires_at_epoch_ms", "activity_name", "input_json", "input_blob_ref", "traceparent", "tenant_alias", "idempotency_key", "task_kind", "target_node", "target_idempotency_key", "instance", "target_instance")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_EPOCH_MS_FIELD_NUMBER: _ClassVar[int]
    ACTIVITY_NAME_FIELD_NUMBER: _ClassVar[int]
    INPUT_JSON_FIELD_NUMBER: _ClassVar[int]
    INPUT_BLOB_REF_FIELD_NUMBER: _ClassVar[int]
    TRACEPARENT_FIELD_NUMBER: _ClassVar[int]
    TENANT_ALIAS_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    TASK_KIND_FIELD_NUMBER: _ClassVar[int]
    TARGET_NODE_FIELD_NUMBER: _ClassVar[int]
    TARGET_IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    TARGET_INSTANCE_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    run_id: str
    step_id: str
    attempt: int
    generation: int
    lease_token: str
    expires_at_epoch_ms: int
    activity_name: str
    input_json: str
    input_blob_ref: str
    traceparent: str
    tenant_alias: str
    idempotency_key: str
    task_kind: str
    target_node: str
    target_idempotency_key: str
    instance: ExecutionInstanceIdentity
    target_instance: ExecutionInstanceIdentity
    def __init__(self, task_id: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., expires_at_epoch_ms: _Optional[int] = ..., activity_name: _Optional[str] = ..., input_json: _Optional[str] = ..., input_blob_ref: _Optional[str] = ..., traceparent: _Optional[str] = ..., tenant_alias: _Optional[str] = ..., idempotency_key: _Optional[str] = ..., task_kind: _Optional[str] = ..., target_node: _Optional[str] = ..., target_idempotency_key: _Optional[str] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ..., target_instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ...) -> None: ...

class PollTasksResponse(_message.Message):
    __slots__ = ("tasks", "retry_after_ms")
    TASKS_FIELD_NUMBER: _ClassVar[int]
    RETRY_AFTER_MS_FIELD_NUMBER: _ClassVar[int]
    tasks: _containers.RepeatedCompositeFieldContainer[TaskLease]
    retry_after_ms: int
    def __init__(self, tasks: _Optional[_Iterable[_Union[TaskLease, _Mapping]]] = ..., retry_after_ms: _Optional[int] = ...) -> None: ...

class HeartbeatRequest(_message.Message):
    __slots__ = ("task_id", "worker_id", "generation", "lease_token", "run_id", "step_id", "attempt", "instance")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    WORKER_ID_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    worker_id: str
    generation: int
    lease_token: str
    run_id: str
    step_id: str
    attempt: int
    instance: ExecutionInstanceIdentity
    def __init__(self, task_id: _Optional[str] = ..., worker_id: _Optional[str] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ...) -> None: ...

class HeartbeatResponse(_message.Message):
    __slots__ = ("lease_expires_at_epoch_ms", "cancel_requested")
    LEASE_EXPIRES_AT_EPOCH_MS_FIELD_NUMBER: _ClassVar[int]
    CANCEL_REQUESTED_FIELD_NUMBER: _ClassVar[int]
    lease_expires_at_epoch_ms: int
    cancel_requested: bool
    def __init__(self, lease_expires_at_epoch_ms: _Optional[int] = ..., cancel_requested: _Optional[bool] = ...) -> None: ...

class CompleteStepRequest(_message.Message):
    __slots__ = ("task_id", "run_id", "step_id", "attempt", "generation", "lease_token", "idempotency_key", "output_json", "output_blob_ref", "output_sha256", "traceparent", "instance", "step_logs")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_JSON_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_BLOB_REF_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_SHA256_FIELD_NUMBER: _ClassVar[int]
    TRACEPARENT_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    STEP_LOGS_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    run_id: str
    step_id: str
    attempt: int
    generation: int
    lease_token: str
    idempotency_key: str
    output_json: str
    output_blob_ref: str
    output_sha256: str
    traceparent: str
    instance: ExecutionInstanceIdentity
    step_logs: StepLogCarry
    def __init__(self, task_id: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., idempotency_key: _Optional[str] = ..., output_json: _Optional[str] = ..., output_blob_ref: _Optional[str] = ..., output_sha256: _Optional[str] = ..., traceparent: _Optional[str] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ..., step_logs: _Optional[_Union[StepLogCarry, _Mapping]] = ...) -> None: ...

class FailStepRequest(_message.Message):
    __slots__ = ("task_id", "run_id", "step_id", "attempt", "generation", "lease_token", "idempotency_key", "error_code", "safe_message", "retryable", "traceparent", "instance", "step_logs")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    ERROR_CODE_FIELD_NUMBER: _ClassVar[int]
    SAFE_MESSAGE_FIELD_NUMBER: _ClassVar[int]
    RETRYABLE_FIELD_NUMBER: _ClassVar[int]
    TRACEPARENT_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    STEP_LOGS_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    run_id: str
    step_id: str
    attempt: int
    generation: int
    lease_token: str
    idempotency_key: str
    error_code: str
    safe_message: str
    retryable: bool
    traceparent: str
    instance: ExecutionInstanceIdentity
    step_logs: StepLogCarry
    def __init__(self, task_id: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., idempotency_key: _Optional[str] = ..., error_code: _Optional[str] = ..., safe_message: _Optional[str] = ..., retryable: _Optional[bool] = ..., traceparent: _Optional[str] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ..., step_logs: _Optional[_Union[StepLogCarry, _Mapping]] = ...) -> None: ...

class ResolveSecretsRequest(_message.Message):
    __slots__ = ("task_id", "run_id", "step_id", "attempt", "generation", "lease_token", "traceparent", "instance")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    TRACEPARENT_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    run_id: str
    step_id: str
    attempt: int
    generation: int
    lease_token: str
    traceparent: str
    instance: ExecutionInstanceIdentity
    def __init__(self, task_id: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., traceparent: _Optional[str] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ...) -> None: ...

class ResolvedSecret(_message.Message):
    __slots__ = ("name", "value", "version")
    NAME_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    name: str
    value: bytes
    version: int
    def __init__(self, name: _Optional[str] = ..., value: _Optional[bytes] = ..., version: _Optional[int] = ...) -> None: ...

class ResolveSecretsResponse(_message.Message):
    __slots__ = ("secrets",)
    SECRETS_FIELD_NUMBER: _ClassVar[int]
    secrets: _containers.RepeatedCompositeFieldContainer[ResolvedSecret]
    def __init__(self, secrets: _Optional[_Iterable[_Union[ResolvedSecret, _Mapping]]] = ...) -> None: ...

class WriteBlobRequest(_message.Message):
    __slots__ = ("header", "chunk")
    HEADER_FIELD_NUMBER: _ClassVar[int]
    CHUNK_FIELD_NUMBER: _ClassVar[int]
    header: WriteBlobHeader
    chunk: bytes
    def __init__(self, header: _Optional[_Union[WriteBlobHeader, _Mapping]] = ..., chunk: _Optional[bytes] = ...) -> None: ...

class WriteBlobHeader(_message.Message):
    __slots__ = ("task_id", "run_id", "step_id", "attempt", "generation", "lease_token", "content_type", "expected_size", "expected_sha256", "instance")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    CONTENT_TYPE_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_SIZE_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_SHA256_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    run_id: str
    step_id: str
    attempt: int
    generation: int
    lease_token: str
    content_type: str
    expected_size: int
    expected_sha256: str
    instance: ExecutionInstanceIdentity
    def __init__(self, task_id: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., content_type: _Optional[str] = ..., expected_size: _Optional[int] = ..., expected_sha256: _Optional[str] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ...) -> None: ...

class WriteBlobResponse(_message.Message):
    __slots__ = ("blob_id", "size", "sha256", "content_type")
    BLOB_ID_FIELD_NUMBER: _ClassVar[int]
    SIZE_FIELD_NUMBER: _ClassVar[int]
    SHA256_FIELD_NUMBER: _ClassVar[int]
    CONTENT_TYPE_FIELD_NUMBER: _ClassVar[int]
    blob_id: str
    size: int
    sha256: str
    content_type: str
    def __init__(self, blob_id: _Optional[str] = ..., size: _Optional[int] = ..., sha256: _Optional[str] = ..., content_type: _Optional[str] = ...) -> None: ...

class ReadBlobRequest(_message.Message):
    __slots__ = ("task_id", "run_id", "step_id", "attempt", "generation", "lease_token", "blob_id", "instance")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    BLOB_ID_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    task_id: str
    run_id: str
    step_id: str
    attempt: int
    generation: int
    lease_token: str
    blob_id: str
    instance: ExecutionInstanceIdentity
    def __init__(self, task_id: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., blob_id: _Optional[str] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ...) -> None: ...

class ReadBlobResponse(_message.Message):
    __slots__ = ("header", "chunk")
    HEADER_FIELD_NUMBER: _ClassVar[int]
    CHUNK_FIELD_NUMBER: _ClassVar[int]
    header: ReadBlobHeader
    chunk: bytes
    def __init__(self, header: _Optional[_Union[ReadBlobHeader, _Mapping]] = ..., chunk: _Optional[bytes] = ...) -> None: ...

class ReadBlobHeader(_message.Message):
    __slots__ = ("blob_id", "size", "sha256", "content_type")
    BLOB_ID_FIELD_NUMBER: _ClassVar[int]
    SIZE_FIELD_NUMBER: _ClassVar[int]
    SHA256_FIELD_NUMBER: _ClassVar[int]
    CONTENT_TYPE_FIELD_NUMBER: _ClassVar[int]
    blob_id: str
    size: int
    sha256: str
    content_type: str
    def __init__(self, blob_id: _Optional[str] = ..., size: _Optional[int] = ..., sha256: _Optional[str] = ..., content_type: _Optional[str] = ...) -> None: ...

class StepCommandResponse(_message.Message):
    __slots__ = ("command_id", "already_applied", "step_status", "run_status")
    COMMAND_ID_FIELD_NUMBER: _ClassVar[int]
    ALREADY_APPLIED_FIELD_NUMBER: _ClassVar[int]
    STEP_STATUS_FIELD_NUMBER: _ClassVar[int]
    RUN_STATUS_FIELD_NUMBER: _ClassVar[int]
    command_id: str
    already_applied: bool
    step_status: str
    run_status: str
    def __init__(self, command_id: _Optional[str] = ..., already_applied: _Optional[bool] = ..., step_status: _Optional[str] = ..., run_status: _Optional[str] = ...) -> None: ...

class DatabaseValue(_message.Message):
    __slots__ = ("null_value", "boolean_value", "integer_value", "decimal_value", "float_value", "text_value", "timestamp_value", "date_value", "binary_value", "json_value")
    NULL_VALUE_FIELD_NUMBER: _ClassVar[int]
    BOOLEAN_VALUE_FIELD_NUMBER: _ClassVar[int]
    INTEGER_VALUE_FIELD_NUMBER: _ClassVar[int]
    DECIMAL_VALUE_FIELD_NUMBER: _ClassVar[int]
    FLOAT_VALUE_FIELD_NUMBER: _ClassVar[int]
    TEXT_VALUE_FIELD_NUMBER: _ClassVar[int]
    TIMESTAMP_VALUE_FIELD_NUMBER: _ClassVar[int]
    DATE_VALUE_FIELD_NUMBER: _ClassVar[int]
    BINARY_VALUE_FIELD_NUMBER: _ClassVar[int]
    JSON_VALUE_FIELD_NUMBER: _ClassVar[int]
    null_value: bool
    boolean_value: bool
    integer_value: str
    decimal_value: str
    float_value: float
    text_value: str
    timestamp_value: str
    date_value: str
    binary_value: bytes
    json_value: str
    def __init__(self, null_value: _Optional[bool] = ..., boolean_value: _Optional[bool] = ..., integer_value: _Optional[str] = ..., decimal_value: _Optional[str] = ..., float_value: _Optional[float] = ..., text_value: _Optional[str] = ..., timestamp_value: _Optional[str] = ..., date_value: _Optional[str] = ..., binary_value: _Optional[bytes] = ..., json_value: _Optional[str] = ...) -> None: ...

class PostgresConnection(_message.Message):
    __slots__ = ("host", "port", "database", "tls", "ca_pem")
    HOST_FIELD_NUMBER: _ClassVar[int]
    PORT_FIELD_NUMBER: _ClassVar[int]
    DATABASE_FIELD_NUMBER: _ClassVar[int]
    TLS_FIELD_NUMBER: _ClassVar[int]
    CA_PEM_FIELD_NUMBER: _ClassVar[int]
    host: str
    port: int
    database: str
    tls: DatabaseTlsMode
    ca_pem: str
    def __init__(self, host: _Optional[str] = ..., port: _Optional[int] = ..., database: _Optional[str] = ..., tls: _Optional[_Union[DatabaseTlsMode, str]] = ..., ca_pem: _Optional[str] = ...) -> None: ...

class DatabaseLimits(_message.Message):
    __slots__ = ("max_statement_bytes", "max_parameters", "max_parameter_bytes", "max_rows", "max_result_bytes", "timeout_ms", "connect_timeout_ms", "pool_size", "idle_timeout_ms")
    MAX_STATEMENT_BYTES_FIELD_NUMBER: _ClassVar[int]
    MAX_PARAMETERS_FIELD_NUMBER: _ClassVar[int]
    MAX_PARAMETER_BYTES_FIELD_NUMBER: _ClassVar[int]
    MAX_ROWS_FIELD_NUMBER: _ClassVar[int]
    MAX_RESULT_BYTES_FIELD_NUMBER: _ClassVar[int]
    TIMEOUT_MS_FIELD_NUMBER: _ClassVar[int]
    CONNECT_TIMEOUT_MS_FIELD_NUMBER: _ClassVar[int]
    POOL_SIZE_FIELD_NUMBER: _ClassVar[int]
    IDLE_TIMEOUT_MS_FIELD_NUMBER: _ClassVar[int]
    max_statement_bytes: int
    max_parameters: int
    max_parameter_bytes: int
    max_rows: int
    max_result_bytes: int
    timeout_ms: int
    connect_timeout_ms: int
    pool_size: int
    idle_timeout_ms: int
    def __init__(self, max_statement_bytes: _Optional[int] = ..., max_parameters: _Optional[int] = ..., max_parameter_bytes: _Optional[int] = ..., max_rows: _Optional[int] = ..., max_result_bytes: _Optional[int] = ..., timeout_ms: _Optional[int] = ..., connect_timeout_ms: _Optional[int] = ..., pool_size: _Optional[int] = ..., idle_timeout_ms: _Optional[int] = ...) -> None: ...

class LakeLimits(_message.Message):
    __slots__ = ("max_record_bytes", "max_records", "timeout_ms")
    MAX_RECORD_BYTES_FIELD_NUMBER: _ClassVar[int]
    MAX_RECORDS_FIELD_NUMBER: _ClassVar[int]
    TIMEOUT_MS_FIELD_NUMBER: _ClassVar[int]
    max_record_bytes: int
    max_records: int
    timeout_ms: int
    def __init__(self, max_record_bytes: _Optional[int] = ..., max_records: _Optional[int] = ..., timeout_ms: _Optional[int] = ...) -> None: ...

class IcebergRestCatalog(_message.Message):
    __slots__ = ("uri", "warehouse", "prefix", "auth", "token_uri", "scope", "region", "signing_name", "vended_credentials", "remote_signing")
    URI_FIELD_NUMBER: _ClassVar[int]
    WAREHOUSE_FIELD_NUMBER: _ClassVar[int]
    PREFIX_FIELD_NUMBER: _ClassVar[int]
    AUTH_FIELD_NUMBER: _ClassVar[int]
    TOKEN_URI_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    REGION_FIELD_NUMBER: _ClassVar[int]
    SIGNING_NAME_FIELD_NUMBER: _ClassVar[int]
    VENDED_CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    REMOTE_SIGNING_FIELD_NUMBER: _ClassVar[int]
    uri: str
    warehouse: str
    prefix: str
    auth: LakeRestAuth
    token_uri: str
    scope: str
    region: str
    signing_name: str
    vended_credentials: bool
    remote_signing: bool
    def __init__(self, uri: _Optional[str] = ..., warehouse: _Optional[str] = ..., prefix: _Optional[str] = ..., auth: _Optional[_Union[LakeRestAuth, str]] = ..., token_uri: _Optional[str] = ..., scope: _Optional[str] = ..., region: _Optional[str] = ..., signing_name: _Optional[str] = ..., vended_credentials: _Optional[bool] = ..., remote_signing: _Optional[bool] = ...) -> None: ...

class IcebergGlueCatalog(_message.Message):
    __slots__ = ("region", "catalog_id", "role_arn", "external_id")
    REGION_FIELD_NUMBER: _ClassVar[int]
    CATALOG_ID_FIELD_NUMBER: _ClassVar[int]
    ROLE_ARN_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_ID_FIELD_NUMBER: _ClassVar[int]
    region: str
    catalog_id: str
    role_arn: str
    external_id: str
    def __init__(self, region: _Optional[str] = ..., catalog_id: _Optional[str] = ..., role_arn: _Optional[str] = ..., external_id: _Optional[str] = ...) -> None: ...

class IcebergHiveCatalog(_message.Message):
    __slots__ = ("uris", "tls_required")
    URIS_FIELD_NUMBER: _ClassVar[int]
    TLS_REQUIRED_FIELD_NUMBER: _ClassVar[int]
    uris: _containers.RepeatedScalarFieldContainer[str]
    tls_required: bool
    def __init__(self, uris: _Optional[_Iterable[str]] = ..., tls_required: _Optional[bool] = ...) -> None: ...

class IcebergJdbcCatalog(_message.Message):
    __slots__ = ("host", "port", "database", "tls", "ca_pem", "engine")
    HOST_FIELD_NUMBER: _ClassVar[int]
    PORT_FIELD_NUMBER: _ClassVar[int]
    DATABASE_FIELD_NUMBER: _ClassVar[int]
    TLS_FIELD_NUMBER: _ClassVar[int]
    CA_PEM_FIELD_NUMBER: _ClassVar[int]
    ENGINE_FIELD_NUMBER: _ClassVar[int]
    host: str
    port: int
    database: str
    tls: DatabaseTlsMode
    ca_pem: str
    engine: str
    def __init__(self, host: _Optional[str] = ..., port: _Optional[int] = ..., database: _Optional[str] = ..., tls: _Optional[_Union[DatabaseTlsMode, str]] = ..., ca_pem: _Optional[str] = ..., engine: _Optional[str] = ...) -> None: ...

class LakeS3Storage(_message.Message):
    __slots__ = ("region", "endpoint", "path_style", "role_arn", "external_id")
    REGION_FIELD_NUMBER: _ClassVar[int]
    ENDPOINT_FIELD_NUMBER: _ClassVar[int]
    PATH_STYLE_FIELD_NUMBER: _ClassVar[int]
    ROLE_ARN_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_ID_FIELD_NUMBER: _ClassVar[int]
    region: str
    endpoint: str
    path_style: bool
    role_arn: str
    external_id: str
    def __init__(self, region: _Optional[str] = ..., endpoint: _Optional[str] = ..., path_style: _Optional[bool] = ..., role_arn: _Optional[str] = ..., external_id: _Optional[str] = ...) -> None: ...

class LakeGcsStorage(_message.Message):
    __slots__ = ("project", "endpoint")
    PROJECT_FIELD_NUMBER: _ClassVar[int]
    ENDPOINT_FIELD_NUMBER: _ClassVar[int]
    project: str
    endpoint: str
    def __init__(self, project: _Optional[str] = ..., endpoint: _Optional[str] = ...) -> None: ...

class LakeAdlsStorage(_message.Message):
    __slots__ = ("account", "endpoint_suffix")
    ACCOUNT_FIELD_NUMBER: _ClassVar[int]
    ENDPOINT_SUFFIX_FIELD_NUMBER: _ClassVar[int]
    account: str
    endpoint_suffix: str
    def __init__(self, account: _Optional[str] = ..., endpoint_suffix: _Optional[str] = ...) -> None: ...

class LakeStorage(_message.Message):
    __slots__ = ("s3", "gcs", "adls", "vended_credentials")
    S3_FIELD_NUMBER: _ClassVar[int]
    GCS_FIELD_NUMBER: _ClassVar[int]
    ADLS_FIELD_NUMBER: _ClassVar[int]
    VENDED_CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    s3: LakeS3Storage
    gcs: LakeGcsStorage
    adls: LakeAdlsStorage
    vended_credentials: bool
    def __init__(self, s3: _Optional[_Union[LakeS3Storage, _Mapping]] = ..., gcs: _Optional[_Union[LakeGcsStorage, _Mapping]] = ..., adls: _Optional[_Union[LakeAdlsStorage, _Mapping]] = ..., vended_credentials: _Optional[bool] = ...) -> None: ...

class IcebergConnection(_message.Message):
    __slots__ = ("rest", "glue", "hive", "jdbc", "storage", "warehouse_locations", "allowed_modes", "egress_ceiling", "limits", "credentials")
    class CredentialsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: bytes
        def __init__(self, key: _Optional[str] = ..., value: _Optional[bytes] = ...) -> None: ...
    REST_FIELD_NUMBER: _ClassVar[int]
    GLUE_FIELD_NUMBER: _ClassVar[int]
    HIVE_FIELD_NUMBER: _ClassVar[int]
    JDBC_FIELD_NUMBER: _ClassVar[int]
    STORAGE_FIELD_NUMBER: _ClassVar[int]
    WAREHOUSE_LOCATIONS_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_MODES_FIELD_NUMBER: _ClassVar[int]
    EGRESS_CEILING_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    rest: IcebergRestCatalog
    glue: IcebergGlueCatalog
    hive: IcebergHiveCatalog
    jdbc: IcebergJdbcCatalog
    storage: LakeStorage
    warehouse_locations: _containers.RepeatedScalarFieldContainer[str]
    allowed_modes: _containers.RepeatedScalarFieldContainer[str]
    egress_ceiling: EgressCeiling
    limits: LakeLimits
    credentials: _containers.ScalarMap[str, bytes]
    def __init__(self, rest: _Optional[_Union[IcebergRestCatalog, _Mapping]] = ..., glue: _Optional[_Union[IcebergGlueCatalog, _Mapping]] = ..., hive: _Optional[_Union[IcebergHiveCatalog, _Mapping]] = ..., jdbc: _Optional[_Union[IcebergJdbcCatalog, _Mapping]] = ..., storage: _Optional[_Union[LakeStorage, _Mapping]] = ..., warehouse_locations: _Optional[_Iterable[str]] = ..., allowed_modes: _Optional[_Iterable[str]] = ..., egress_ceiling: _Optional[_Union[EgressCeiling, str]] = ..., limits: _Optional[_Union[LakeLimits, _Mapping]] = ..., credentials: _Optional[_Mapping[str, bytes]] = ...) -> None: ...

class ObjectStorageConnection(_message.Message):
    __slots__ = ("storage", "prefix", "formats", "conditional_create", "egress_ceiling", "limits", "credentials")
    class CredentialsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: bytes
        def __init__(self, key: _Optional[str] = ..., value: _Optional[bytes] = ...) -> None: ...
    STORAGE_FIELD_NUMBER: _ClassVar[int]
    PREFIX_FIELD_NUMBER: _ClassVar[int]
    FORMATS_FIELD_NUMBER: _ClassVar[int]
    CONDITIONAL_CREATE_FIELD_NUMBER: _ClassVar[int]
    EGRESS_CEILING_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    storage: LakeStorage
    prefix: str
    formats: _containers.RepeatedScalarFieldContainer[str]
    conditional_create: LakeConditionalCreate
    egress_ceiling: EgressCeiling
    limits: LakeLimits
    credentials: _containers.ScalarMap[str, bytes]
    def __init__(self, storage: _Optional[_Union[LakeStorage, _Mapping]] = ..., prefix: _Optional[str] = ..., formats: _Optional[_Iterable[str]] = ..., conditional_create: _Optional[_Union[LakeConditionalCreate, str]] = ..., egress_ceiling: _Optional[_Union[EgressCeiling, str]] = ..., limits: _Optional[_Union[LakeLimits, _Mapping]] = ..., credentials: _Optional[_Mapping[str, bytes]] = ...) -> None: ...

class ClickHouseConnection(_message.Message):
    __slots__ = ("url", "database", "ca_pem", "egress_ceiling", "limits", "credentials")
    class CredentialsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: bytes
        def __init__(self, key: _Optional[str] = ..., value: _Optional[bytes] = ...) -> None: ...
    URL_FIELD_NUMBER: _ClassVar[int]
    DATABASE_FIELD_NUMBER: _ClassVar[int]
    CA_PEM_FIELD_NUMBER: _ClassVar[int]
    EGRESS_CEILING_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    url: str
    database: str
    ca_pem: str
    egress_ceiling: EgressCeiling
    limits: LakeLimits
    credentials: _containers.ScalarMap[str, bytes]
    def __init__(self, url: _Optional[str] = ..., database: _Optional[str] = ..., ca_pem: _Optional[str] = ..., egress_ceiling: _Optional[_Union[EgressCeiling, str]] = ..., limits: _Optional[_Union[LakeLimits, _Mapping]] = ..., credentials: _Optional[_Mapping[str, bytes]] = ...) -> None: ...

class ResolvedDatabase(_message.Message):
    __slots__ = ("connection_id", "connection_revision", "postgres", "operation", "statement", "parameters", "limits", "credential", "lease_expires_at_epoch_ms", "namespace_id", "connection_name", "tenant_id", "iceberg", "object_storage", "clickhouse")
    CONNECTION_ID_FIELD_NUMBER: _ClassVar[int]
    CONNECTION_REVISION_FIELD_NUMBER: _ClassVar[int]
    POSTGRES_FIELD_NUMBER: _ClassVar[int]
    OPERATION_FIELD_NUMBER: _ClassVar[int]
    STATEMENT_FIELD_NUMBER: _ClassVar[int]
    PARAMETERS_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    CREDENTIAL_FIELD_NUMBER: _ClassVar[int]
    LEASE_EXPIRES_AT_EPOCH_MS_FIELD_NUMBER: _ClassVar[int]
    NAMESPACE_ID_FIELD_NUMBER: _ClassVar[int]
    CONNECTION_NAME_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    ICEBERG_FIELD_NUMBER: _ClassVar[int]
    OBJECT_STORAGE_FIELD_NUMBER: _ClassVar[int]
    CLICKHOUSE_FIELD_NUMBER: _ClassVar[int]
    connection_id: str
    connection_revision: int
    postgres: PostgresConnection
    operation: DatabaseOperationKind
    statement: str
    parameters: _containers.RepeatedCompositeFieldContainer[DatabaseValue]
    limits: DatabaseLimits
    credential: ResolvedSecret
    lease_expires_at_epoch_ms: int
    namespace_id: str
    connection_name: str
    tenant_id: str
    iceberg: IcebergConnection
    object_storage: ObjectStorageConnection
    clickhouse: ClickHouseConnection
    def __init__(self, connection_id: _Optional[str] = ..., connection_revision: _Optional[int] = ..., postgres: _Optional[_Union[PostgresConnection, _Mapping]] = ..., operation: _Optional[_Union[DatabaseOperationKind, str]] = ..., statement: _Optional[str] = ..., parameters: _Optional[_Iterable[_Union[DatabaseValue, _Mapping]]] = ..., limits: _Optional[_Union[DatabaseLimits, _Mapping]] = ..., credential: _Optional[_Union[ResolvedSecret, _Mapping]] = ..., lease_expires_at_epoch_ms: _Optional[int] = ..., namespace_id: _Optional[str] = ..., connection_name: _Optional[str] = ..., tenant_id: _Optional[str] = ..., iceberg: _Optional[_Union[IcebergConnection, _Mapping]] = ..., object_storage: _Optional[_Union[ObjectStorageConnection, _Mapping]] = ..., clickhouse: _Optional[_Union[ClickHouseConnection, _Mapping]] = ...) -> None: ...

class AppendStepLogsRequest(_message.Message):
    __slots__ = ("worker_id", "session_token", "task_id", "generation", "lease_token", "run_id", "step_id", "attempt", "instance", "records")
    WORKER_ID_FIELD_NUMBER: _ClassVar[int]
    SESSION_TOKEN_FIELD_NUMBER: _ClassVar[int]
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    LEASE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    STEP_ID_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    INSTANCE_FIELD_NUMBER: _ClassVar[int]
    RECORDS_FIELD_NUMBER: _ClassVar[int]
    worker_id: str
    session_token: str
    task_id: str
    generation: int
    lease_token: str
    run_id: str
    step_id: str
    attempt: int
    instance: ExecutionInstanceIdentity
    records: _containers.RepeatedCompositeFieldContainer[StepLogRecord]
    def __init__(self, worker_id: _Optional[str] = ..., session_token: _Optional[str] = ..., task_id: _Optional[str] = ..., generation: _Optional[int] = ..., lease_token: _Optional[str] = ..., run_id: _Optional[str] = ..., step_id: _Optional[str] = ..., attempt: _Optional[int] = ..., instance: _Optional[_Union[ExecutionInstanceIdentity, _Mapping]] = ..., records: _Optional[_Iterable[_Union[StepLogRecord, _Mapping]]] = ...) -> None: ...

class StepLogCarry(_message.Message):
    __slots__ = ("records", "highest_sequence")
    RECORDS_FIELD_NUMBER: _ClassVar[int]
    HIGHEST_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    records: _containers.RepeatedCompositeFieldContainer[StepLogRecord]
    highest_sequence: int
    def __init__(self, records: _Optional[_Iterable[_Union[StepLogRecord, _Mapping]]] = ..., highest_sequence: _Optional[int] = ...) -> None: ...

class StepLogRecord(_message.Message):
    __slots__ = ("sequence", "worker_time_epoch_ms", "level", "message", "fields", "exception", "truncated")
    SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    WORKER_TIME_EPOCH_MS_FIELD_NUMBER: _ClassVar[int]
    LEVEL_FIELD_NUMBER: _ClassVar[int]
    MESSAGE_FIELD_NUMBER: _ClassVar[int]
    FIELDS_FIELD_NUMBER: _ClassVar[int]
    EXCEPTION_FIELD_NUMBER: _ClassVar[int]
    TRUNCATED_FIELD_NUMBER: _ClassVar[int]
    sequence: int
    worker_time_epoch_ms: int
    level: StepLogLevel
    message: str
    fields: _containers.RepeatedCompositeFieldContainer[StepLogField]
    exception: str
    truncated: bool
    def __init__(self, sequence: _Optional[int] = ..., worker_time_epoch_ms: _Optional[int] = ..., level: _Optional[_Union[StepLogLevel, str]] = ..., message: _Optional[str] = ..., fields: _Optional[_Iterable[_Union[StepLogField, _Mapping]]] = ..., exception: _Optional[str] = ..., truncated: _Optional[bool] = ...) -> None: ...

class StepLogField(_message.Message):
    __slots__ = ("key", "string_value", "int_value", "double_value", "bool_value")
    KEY_FIELD_NUMBER: _ClassVar[int]
    STRING_VALUE_FIELD_NUMBER: _ClassVar[int]
    INT_VALUE_FIELD_NUMBER: _ClassVar[int]
    DOUBLE_VALUE_FIELD_NUMBER: _ClassVar[int]
    BOOL_VALUE_FIELD_NUMBER: _ClassVar[int]
    key: str
    string_value: str
    int_value: int
    double_value: float
    bool_value: bool
    def __init__(self, key: _Optional[str] = ..., string_value: _Optional[str] = ..., int_value: _Optional[int] = ..., double_value: _Optional[float] = ..., bool_value: _Optional[bool] = ...) -> None: ...

class AppendStepLogsResponse(_message.Message):
    __slots__ = ("verdict", "stop_reason", "stored_through_sequence", "retry_after_ms")
    VERDICT_FIELD_NUMBER: _ClassVar[int]
    STOP_REASON_FIELD_NUMBER: _ClassVar[int]
    STORED_THROUGH_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    RETRY_AFTER_MS_FIELD_NUMBER: _ClassVar[int]
    verdict: StepLogVerdict
    stop_reason: StepLogStopReason
    stored_through_sequence: int
    retry_after_ms: int
    def __init__(self, verdict: _Optional[_Union[StepLogVerdict, str]] = ..., stop_reason: _Optional[_Union[StepLogStopReason, str]] = ..., stored_through_sequence: _Optional[int] = ..., retry_after_ms: _Optional[int] = ...) -> None: ...

class StepLogPolicy(_message.Message):
    __slots__ = ("enabled",)
    ENABLED_FIELD_NUMBER: _ClassVar[int]
    enabled: bool
    def __init__(self, enabled: _Optional[bool] = ...) -> None: ...

class AiEndpoint(_message.Message):
    __slots__ = ("kind", "base_url", "region", "api_version", "deployment", "prompt_caching", "entra_authority")
    KIND_FIELD_NUMBER: _ClassVar[int]
    BASE_URL_FIELD_NUMBER: _ClassVar[int]
    REGION_FIELD_NUMBER: _ClassVar[int]
    API_VERSION_FIELD_NUMBER: _ClassVar[int]
    DEPLOYMENT_FIELD_NUMBER: _ClassVar[int]
    PROMPT_CACHING_FIELD_NUMBER: _ClassVar[int]
    ENTRA_AUTHORITY_FIELD_NUMBER: _ClassVar[int]
    kind: AiProviderKind
    base_url: str
    region: str
    api_version: str
    deployment: str
    prompt_caching: bool
    entra_authority: str
    def __init__(self, kind: _Optional[_Union[AiProviderKind, str]] = ..., base_url: _Optional[str] = ..., region: _Optional[str] = ..., api_version: _Optional[str] = ..., deployment: _Optional[str] = ..., prompt_caching: _Optional[bool] = ..., entra_authority: _Optional[str] = ...) -> None: ...

class AiLimits(_message.Message):
    __slots__ = ("attempt_timeout_ms", "max_response_bytes", "max_stream_events", "max_output_tokens")
    ATTEMPT_TIMEOUT_MS_FIELD_NUMBER: _ClassVar[int]
    MAX_RESPONSE_BYTES_FIELD_NUMBER: _ClassVar[int]
    MAX_STREAM_EVENTS_FIELD_NUMBER: _ClassVar[int]
    MAX_OUTPUT_TOKENS_FIELD_NUMBER: _ClassVar[int]
    attempt_timeout_ms: int
    max_response_bytes: int
    max_stream_events: int
    max_output_tokens: int
    def __init__(self, attempt_timeout_ms: _Optional[int] = ..., max_response_bytes: _Optional[int] = ..., max_stream_events: _Optional[int] = ..., max_output_tokens: _Optional[int] = ...) -> None: ...

class ResolvedModelCall(_message.Message):
    __slots__ = ("task", "endpoint", "model_id", "effort", "request_json", "request_blob_ref", "request_sha256", "native_structured_output", "stream_tokens", "limits", "credentials", "lease_expires_at_epoch_ms", "namespace_id", "tenant_id", "provider_name", "provider_revision", "turn")
    TASK_FIELD_NUMBER: _ClassVar[int]
    ENDPOINT_FIELD_NUMBER: _ClassVar[int]
    MODEL_ID_FIELD_NUMBER: _ClassVar[int]
    EFFORT_FIELD_NUMBER: _ClassVar[int]
    REQUEST_JSON_FIELD_NUMBER: _ClassVar[int]
    REQUEST_BLOB_REF_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    NATIVE_STRUCTURED_OUTPUT_FIELD_NUMBER: _ClassVar[int]
    STREAM_TOKENS_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    LEASE_EXPIRES_AT_EPOCH_MS_FIELD_NUMBER: _ClassVar[int]
    NAMESPACE_ID_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    PROVIDER_NAME_FIELD_NUMBER: _ClassVar[int]
    PROVIDER_REVISION_FIELD_NUMBER: _ClassVar[int]
    TURN_FIELD_NUMBER: _ClassVar[int]
    task: AiTaskKind
    endpoint: AiEndpoint
    model_id: str
    effort: str
    request_json: str
    request_blob_ref: str
    request_sha256: bytes
    native_structured_output: bool
    stream_tokens: bool
    limits: AiLimits
    credentials: _containers.RepeatedCompositeFieldContainer[ResolvedSecret]
    lease_expires_at_epoch_ms: int
    namespace_id: str
    tenant_id: str
    provider_name: str
    provider_revision: int
    turn: int
    def __init__(self, task: _Optional[_Union[AiTaskKind, str]] = ..., endpoint: _Optional[_Union[AiEndpoint, _Mapping]] = ..., model_id: _Optional[str] = ..., effort: _Optional[str] = ..., request_json: _Optional[str] = ..., request_blob_ref: _Optional[str] = ..., request_sha256: _Optional[bytes] = ..., native_structured_output: _Optional[bool] = ..., stream_tokens: _Optional[bool] = ..., limits: _Optional[_Union[AiLimits, _Mapping]] = ..., credentials: _Optional[_Iterable[_Union[ResolvedSecret, _Mapping]]] = ..., lease_expires_at_epoch_ms: _Optional[int] = ..., namespace_id: _Optional[str] = ..., tenant_id: _Optional[str] = ..., provider_name: _Optional[str] = ..., provider_revision: _Optional[int] = ..., turn: _Optional[int] = ...) -> None: ...

class McpEndpoint(_message.Message):
    __slots__ = ("url", "protocol_version", "auth_mode", "client_id", "token_endpoint", "resource", "scopes", "issuer")
    URL_FIELD_NUMBER: _ClassVar[int]
    PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    AUTH_MODE_FIELD_NUMBER: _ClassVar[int]
    CLIENT_ID_FIELD_NUMBER: _ClassVar[int]
    TOKEN_ENDPOINT_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_FIELD_NUMBER: _ClassVar[int]
    SCOPES_FIELD_NUMBER: _ClassVar[int]
    ISSUER_FIELD_NUMBER: _ClassVar[int]
    url: str
    protocol_version: str
    auth_mode: str
    client_id: str
    token_endpoint: str
    resource: str
    scopes: _containers.RepeatedScalarFieldContainer[str]
    issuer: str
    def __init__(self, url: _Optional[str] = ..., protocol_version: _Optional[str] = ..., auth_mode: _Optional[str] = ..., client_id: _Optional[str] = ..., token_endpoint: _Optional[str] = ..., resource: _Optional[str] = ..., scopes: _Optional[_Iterable[str]] = ..., issuer: _Optional[str] = ...) -> None: ...

class ResolvedMcpCall(_message.Message):
    __slots__ = ("task", "endpoint", "tool_name", "arguments_json", "expected_description_sha256", "expected_input_schema_sha256", "expected_output_schema_sha256", "idempotency_key", "limits", "credentials", "lease_expires_at_epoch_ms", "namespace_id", "tenant_id", "server_name", "server_revision")
    TASK_FIELD_NUMBER: _ClassVar[int]
    ENDPOINT_FIELD_NUMBER: _ClassVar[int]
    TOOL_NAME_FIELD_NUMBER: _ClassVar[int]
    ARGUMENTS_JSON_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_DESCRIPTION_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_INPUT_SCHEMA_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_OUTPUT_SCHEMA_SHA256_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    CREDENTIALS_FIELD_NUMBER: _ClassVar[int]
    LEASE_EXPIRES_AT_EPOCH_MS_FIELD_NUMBER: _ClassVar[int]
    NAMESPACE_ID_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SERVER_NAME_FIELD_NUMBER: _ClassVar[int]
    SERVER_REVISION_FIELD_NUMBER: _ClassVar[int]
    task: AiTaskKind
    endpoint: McpEndpoint
    tool_name: str
    arguments_json: str
    expected_description_sha256: bytes
    expected_input_schema_sha256: bytes
    expected_output_schema_sha256: bytes
    idempotency_key: str
    limits: AiLimits
    credentials: _containers.RepeatedCompositeFieldContainer[ResolvedSecret]
    lease_expires_at_epoch_ms: int
    namespace_id: str
    tenant_id: str
    server_name: str
    server_revision: int
    def __init__(self, task: _Optional[_Union[AiTaskKind, str]] = ..., endpoint: _Optional[_Union[McpEndpoint, _Mapping]] = ..., tool_name: _Optional[str] = ..., arguments_json: _Optional[str] = ..., expected_description_sha256: _Optional[bytes] = ..., expected_input_schema_sha256: _Optional[bytes] = ..., expected_output_schema_sha256: _Optional[bytes] = ..., idempotency_key: _Optional[str] = ..., limits: _Optional[_Union[AiLimits, _Mapping]] = ..., credentials: _Optional[_Iterable[_Union[ResolvedSecret, _Mapping]]] = ..., lease_expires_at_epoch_ms: _Optional[int] = ..., namespace_id: _Optional[str] = ..., tenant_id: _Optional[str] = ..., server_name: _Optional[str] = ..., server_revision: _Optional[int] = ...) -> None: ...
