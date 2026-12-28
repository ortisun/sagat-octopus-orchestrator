import { CATALOG } from './catalog.js';

/** The canonical error codes of the SDKs (sdks/SPEC.md §2). */
export type ErrorCode =
  | 'BAD_REQUEST'
  | 'UNAUTHENTICATED'
  | 'FORBIDDEN'
  | 'NOT_FOUND'
  | 'CONFLICT'
  | 'VALIDATION_FAILED'
  | 'RATE_LIMITED'
  | 'QUOTA_EXCEEDED'
  | 'UNAVAILABLE'
  | 'INTERNAL'
  | 'STALE_ATTEMPT'
  | 'IDEMPOTENCY_KEY_REUSED'
  | 'NOT_BOUND'
  | 'SECRET_NOT_USABLE'
  | 'UNSUPPORTED_PROTOCOL'
  | 'TRANSPORT'
  | 'CANCELLED'
  | 'PROTOCOL'
  | 'PAYLOAD_TOO_LARGE'
  | 'ICEBERG_TABLE_NOT_FOUND'
  | 'ICEBERG_UNSUPPORTED_TABLE'
  | 'ICEBERG_LOCATION_NOT_ALLOWED'
  | 'ICEBERG_SCHEMA_MISMATCH'
  | 'ICEBERG_DUPLICATE_KEY'
  | 'ICEBERG_SCOPE_VIOLATION'
  | 'ICEBERG_COMMIT_CONFLICT'
  | 'ICEBERG_REVERT_BLOCKED'
  | 'ICEBERG_LIMIT_EXCEEDED'
  | 'CATALOG_UNAVAILABLE'
  | 'STORAGE_UNAVAILABLE'
  | 'DESTINATION_KEY_CONSTRAINT_MISSING'
  | 'DESTINATION_SCHEMA_MISMATCH'
  | 'DESTINATION_DEDUPLICATION_NOT_CONFIRMED'
  | 'DESTINATION_OBJECT_CONFLICT'
  | 'DESTINATION_DELIVERY_BOUND_EXCEEDED'
  | 'DESTINATION_SUBSCRIPTION_SHARED'
  | 'DESTINATION_AUTH_FAILED'
  | 'DESTINATION_UNAVAILABLE'
  | 'DESTINATION_SUBSCRIPTION_UNUSABLE'
  | 'DESTINATION_FAILED'
  | 'LAKE_HOST_PROTOCOL'
  | 'LAKE_SANDBOX_UNAVAILABLE'
  | 'CLASSIFICATION_EGRESS_REFUSED'
  | 'OUTCOME_UNKNOWN'
  | 'AI_BUDGET_EXHAUSTED'
  | 'AI_DEADLINE_EXCEEDED'
  | 'AI_OUTPUT_INVALID'
  | 'AI_OUTPUT_TRUNCATED'
  | 'AI_MODEL_REFUSED'
  | 'AI_TOOL_DENIED'
  | 'CLASSIFICATION_LOOSENED'
  | 'UNATTENDED_WRITE_TOOL'
  | 'AI_REQUEST_INVALID'
  | 'AI_CONTEXT_TOO_LARGE'
  | 'AI_PROVIDER_AUTH'
  | 'AI_PROVIDER_REJECTED'
  | 'AI_RATE_LIMITED'
  | 'AI_PROVIDER_UNAVAILABLE'
  | 'AI_RESPONSE_INCOMPLETE'
  | 'AI_CREDENTIAL_UNAVAILABLE'
  | 'AI_DESTINATION_DENIED'
  | 'AI_CAPABILITY_UNAVAILABLE'
  | 'AI_RESPONSE_LIMIT'
  | 'AI_TOOL_CHANGED'
  | 'AI_MCP_AUTH'
  | 'AI_MCP_PROTOCOL_ERROR'
  | 'AI_MCP_UNAVAILABLE'
  | 'MCP_UNSUPPORTED_RESULT'
  | 'SECRET_IN_OUTPUT'
  | 'CHILD_INPUT_INVALID'
  | 'RUN_INPUT_SCHEMA_UNUSABLE'
  | 'RUN_DATA_LIMIT'
  | 'WORKER_ERROR';

export interface SagatErrorInit {
  code: ErrorCode;
  message: string;
  /** The HTTP status, or the gRPC status name; null before any answer. */
  status?: number | string | null;
  /** Defaults to the catalog's value for the code. */
  retryable?: boolean;
  traceId?: string;
  /** The server's stable sub-reason (`details.reason`, or the gRPC `x-sagat-error` value). */
  reason?: string | null;
  retryAfterMs?: number | null;
  /** Design 043: `details.field`, a JSON pointer whose segments are names the schema declares and array indices. */
  field?: string | null;
  /** Design 043: `details.rule`, the closed keyword of the input schema that failed. */
  rule?: string | null;
}

const entries = new Map(CATALOG.map((entry) => [entry.code, entry]));

/** What to do about a code: the fixed sentence of the catalog. */
export function remediationOf(code: ErrorCode): string {
  return entries.get(code)?.remediation ?? 'Report the trace id to the operator.';
}

/** The default `retryable` of a code, for an error the server did not classify itself. */
export function retryableByDefault(code: ErrorCode): boolean {
  return entries.get(code)?.retryable ?? false;
}

/** The errors a call may be repeated after (SPEC §5): never a 4xx other than 429, whatever its body claims. */
const RETRIABLE: ReadonlySet<ErrorCode> = new Set<ErrorCode>(['TRANSPORT', 'UNAVAILABLE', 'RATE_LIMITED', 'INTERNAL']);

/** Errors the SDK itself made because the token provider failed, which a server's answer can never be (SPEC §5). */
const PROVIDER_FAILURES = new WeakSet<object>();

/** The token provider threw: nothing was sent, so repeating is harmless; only the SDK can make this error. */
export function providerFailure(): SagatError {
  const error = new SagatError({ code: 'UNAUTHENTICATED', message: 'the token provider failed', reason: 'TOKEN_PROVIDER_FAILED', retryable: true });
  PROVIDER_FAILURES.add(error);
  return error;
}

/**
 * Whether repeating the call that raised `error` is allowed: its code is retriable and it says it may be, or the token
 * provider failed before anything was sent (a result already computed is not lost to a hiccup of the identity provider).
 */
export function isRetriable(error: { code: ErrorCode; retryable: boolean }): boolean {
  return error.retryable && (RETRIABLE.has(error.code) || PROVIDER_FAILURES.has(error));
}

/** The code the catalog gives an HTTP status when the body carried no envelope. */
export function codeOfHttpStatus(status: number): ErrorCode {
  for (const entry of CATALOG) {
    if (entry.origin === 'rest' && entry.http.includes(status)) {
      return entry.code as ErrorCode;
    }
  }
  return status >= 500 ? 'INTERNAL' : 'BAD_REQUEST';
}

const MAX_MESSAGE = 512;

/** The longest wait the SDK takes from what a server says (`Retry-After`, `retry_after_ms`). */
export const MAX_WAIT_MS = 60_000;

/**
 * The one error an SDK raises. `message` is safe to log: it never holds a payload, a token or a
 * secret; `remediation` says what to do about `code`.
 */
export class SagatError extends Error {
  readonly code: ErrorCode;
  readonly status: number | string | null;
  readonly retryable: boolean;
  readonly traceId: string;
  readonly reason: string | null;
  readonly retryAfterMs: number | null;
  readonly remediation: string;
  /** `details.field` of the server, if it sent one (design 043): never a value of the input. */
  readonly field: string | null;
  /** `details.rule` of the server, if it sent one (design 043). */
  readonly rule: string | null;

  constructor(init: SagatErrorInit) {
    // What a server says is bounded (SPEC §10): its words are cut, a trace id that is not 32 hexadecimal
    // characters is not repeated, and no wait it asks for is longer than a minute.
    super(init.message.slice(0, MAX_MESSAGE));
    this.name = 'SagatError';
    this.code = init.code;
    this.status = init.status ?? null;
    this.retryable = init.retryable ?? retryableByDefault(init.code);
    this.traceId = init.traceId !== undefined && /^[0-9a-f]{32}$/.test(init.traceId) ? init.traceId : '';
    this.reason = init.reason === undefined || init.reason === null ? null : init.reason.slice(0, 128);
    this.retryAfterMs = init.retryAfterMs === undefined || init.retryAfterMs === null ? null : Math.min(init.retryAfterMs, MAX_WAIT_MS);
    this.remediation = remediationOf(init.code);
    this.field = init.field === undefined || init.field === null ? null : init.field.slice(0, 512);
    this.rule = init.rule === undefined || init.rule === null ? null : init.rule.slice(0, 64);
  }

  /** The fields that are compared across SDKs; the message is the SDK's own words. */
  toJSON(): Record<string, unknown> {
    const fields: Record<string, unknown> = {
      code: this.code,
      status: this.status,
      retryable: this.retryable,
      traceId: this.traceId,
      reason: this.reason,
      retryAfterMs: this.retryAfterMs,
      remediation: this.remediation,
      message: this.message,
    };
    // only when the server sent them, so every other refusal reads as it always has
    if (this.field !== null) fields['field'] = this.field;
    if (this.rule !== null) fields['rule'] = this.rule;
    return fields;
  }
}

/** A failure the SDK raises about its own input before anything is sent. */
export function invalid(message: string): SagatError {
  return new SagatError({ code: 'VALIDATION_FAILED', message });
}
