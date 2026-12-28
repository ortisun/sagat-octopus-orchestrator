// Package workflow builds the workflow IR (workflow.schema.json): pure, deterministic constructors
// with no side effect. Build returns the document the server validates and versions, and JSON its
// canonical text (UTF-8, keys sorted, no insignificant whitespace), byte-identical to the one the
// other SDKs write for the same program (sdks/SPEC.md, section 7).
//
// A Builder is a chain of nodes: the body of a workflow, of a parallel branch or of a saga. The
// methods return the builder so that calls chain; the first mistake the builder can see (a bad name,
// a duplicate id, a parallel with one branch...) is remembered, the calls after it do nothing, and
// Build, JSON and Err return it as a *sagat.Error with the code VALIDATION_FAILED. A mistake is
// therefore raised by the call that adds the node, and reported where the document is asked for.
//
//	doc, err := workflow.New("order-flow").
//		Description("charges and ships").
//		Step("charge", "payments.charge", workflow.Retry(workflow.MaxAttempts(3))).
//		Sleep("pause", 2*time.Second).
//		Step("ship", "shipping.ship").
//		Build()
package workflow

import (
	"regexp"
	"strings"
	"time"
	"unicode"

	sagat "github.com/ortisun/sagat-octopus-orchestrator/sdks/go"
	"github.com/ortisun/sagat-octopus-orchestrator/sdks/go/internal/jsonx"
	"github.com/ortisun/sagat-octopus-orchestrator/sdks/go/workflow/ops"
)

type node = map[string]any

// SwitchCase is one ordered branch of a switch decision.
type SwitchCase struct {
	ID     string
	When   string
	Target string
}

// ApprovalRole is a built-in namespace role that may decide an approval.
type ApprovalRole string

const (
	ApprovalAdmin     ApprovalRole = "admin"
	ApprovalDeveloper ApprovalRole = "developer"
	ApprovalOperator  ApprovalRole = "operator"
)

// ApprovalPolicy pins the subjects and built-in roles eligible to decide an approval.
type ApprovalPolicy struct {
	Subjects         []string
	Roles            []ApprovalRole
	ExcludeInitiator *bool
}

var nodeIDPattern = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9_.-]{0,63}$`)
var namePattern = regexp.MustCompile(`^[a-z][a-z0-9-]{2,63}$`)
var artifactDigestPattern = regexp.MustCompile(`^sha256:[0-9a-f]{64}$`)

// Builder builds a workflow, or a nested flow (see Flow).
type Builder struct {
	name        string
	description *string
	labels      map[string]string
	triggers    []Trigger
	input       map[string]any
	output      map[string]any
	state       map[string]any
	limits      map[string]any
	chainPolicy map[string]any
	bodies      map[string]*Builder

	nodes    []node
	embedded []*Builder
	ids      map[string]struct{}
	err      error

	// sagaID is the id of the saga whose body this flow is, once it was joined as one.
	sagaID string
}

// New starts a workflow definition. The name is lower case letters, digits and dashes, 3 to 64,
// starting with a letter.
func New(name string) *Builder {
	b := &Builder{name: name, labels: map[string]string{}, bodies: map[string]*Builder{}, ids: map[string]struct{}{}}
	if !namePattern.MatchString(name) {
		b.fail(sagat.Invalid("a workflow name is lower case letters, digits and dashes, 3 to 64: %q", name))
	}
	return b
}

// Flow starts a nested flow: the body of a Saga or a branch of Parallel. It has no name and cannot
// be built on its own.
func Flow() *Builder { return &Builder{labels: map[string]string{}, ids: map[string]struct{}{}} }

func (b *Builder) fail(err error) *Builder {
	if b.err == nil {
		b.err = err
	}
	return b
}

// Err returns the first mistake the builder saw, or nil.
func (b *Builder) Err() error { return b.err }

func (b *Builder) push(n node) *Builder {
	if b.err != nil {
		return b
	}
	id, _ := n["id"].(string)
	if id == "" {
		return b.fail(sagat.Invalid("a node needs an id"))
	}
	if !nodeIDPattern.MatchString(id) {
		return b.fail(sagat.Invalid("invalid node id"))
	}
	// An id is checked when its node is added to its flow, and again by Build over the whole document.
	if _, twice := b.ids[id]; twice {
		return b.fail(sagat.Invalid("the node id %q is used twice", id))
	}
	if b.sagaID != "" && n["type"] == "end" {
		return b.fail(sagat.Invalid("saga %s cannot hold an end node", b.sagaID))
	}
	b.ids[id] = struct{}{}
	b.nodes = append(b.nodes, n)
	return b
}

// ---- the metadata of the workflow

// Description sets the description of the workflow.
func (b *Builder) Description(text string) *Builder {
	b.description = &text
	return b
}

// Label sets a label of the workflow.
func (b *Builder) Label(key, value string) *Builder {
	b.labels[key] = value
	return b
}

// Trigger adds a trigger.
func (b *Builder) Trigger(t Trigger) *Builder {
	b.triggers = append(b.triggers, t)
	return b
}

// InputSchema sets the JSON schema of the run input.
func (b *Builder) InputSchema(schema map[string]any) *Builder {
	b.input = schema
	return b
}

// OutputSchema sets the JSON schema of the run output.
func (b *Builder) OutputSchema(schema map[string]any) *Builder {
	b.output = schema
	return b
}

// Limits lowers the workflow instance and nesting ceilings. Omitted fields keep the platform default.
func (b *Builder) Limits(opts ...LimitOption) *Builder {
	if b.err != nil {
		return b
	}
	limits := map[string]any{}
	for _, opt := range opts {
		opt(limits)
	}
	if value, present := limits["maxInstances"]; present {
		n := value.(int64)
		if n < 1 || n > 100000 {
			return b.fail(sagat.Invalid("limits maxInstances must be between 1 and 100000"))
		}
	}
	if value, present := limits["maxDepth"]; present {
		n := value.(int64)
		if n < 1 || n > 8 {
			return b.fail(sagat.Invalid("limits maxDepth must be between 1 and 8"))
		}
	}
	b.limits = limits
	return b
}

// ChainPolicy sets the finite lifetime shared by every run in a continuation chain.
func (b *Builder) ChainPolicy(maxSegments int, timeout time.Duration) *Builder {
	if b.err != nil {
		return b
	}
	if maxSegments < 1 || maxSegments > 10000 {
		return b.fail(sagat.Invalid("chainPolicy maxSegments must be between 1 and 10000"))
	}
	if timeout%time.Millisecond != 0 {
		return b.fail(sagat.Invalid("chainPolicy timeoutMs must be a whole number of milliseconds"))
	}
	timeoutMs := millis(timeout)
	if timeoutMs < 1 || timeoutMs > 31622400000 {
		return b.fail(sagat.Invalid("chainPolicy timeoutMs must be between 1 and 31622400000"))
	}
	b.chainPolicy = map[string]any{"maxSegments": maxSegments, "timeoutMs": timeoutMs}
	return b
}

// ---- the nodes

// Step adds an activity executed by a worker.
func (b *Builder) Step(id, activity string, opts ...StepOption) *Builder {
	if b.err != nil {
		return b
	}
	if activity == "" {
		return b.fail(sagat.Invalid("step %s needs an activity name", id))
	}
	spec := &stepSpec{fields: map[string]any{}}
	for _, opt := range opts {
		opt(spec)
	}
	if spec.err != nil {
		return b.fail(spec.err)
	}
	if irreversible, _ := spec.fields["irreversible"].(bool); irreversible && spec.fields["compensateWith"] != nil && spec.fields["compensateWith"] != "" {
		return b.fail(sagat.Invalid("step %s cannot be irreversible and have a compensation", id))
	}
	n := node{"id": id, "type": "activity", "activity": activity}
	for key, value := range spec.fields {
		n[key] = value
	}
	return b.push(n)
}

// Script adds a pinned script artifact executed by an isolated runner.
func (b *Builder) Script(id, artifactDigest string, opts ...ScriptOption) *Builder {
	if b.err != nil {
		return b
	}
	if !artifactDigestPattern.MatchString(artifactDigest) {
		return b.fail(sagat.Invalid("script %s needs a sha256 artifact digest", id))
	}
	n := node{"id": id, "type": "script", "artifactDigest": artifactDigest}
	for _, opt := range opts {
		opt(n)
	}
	if secrets, ok := n["secrets"].([]any); ok {
		for _, value := range secrets {
			if name, ok := value.(string); !ok || !secretName.MatchString(name) {
				return b.fail(sagat.Invalid("script %s names a secret that is not a name", id))
			}
		}
	}
	return b.push(n)
}

// Sleep adds a timer: waits for a duration of at least a millisecond. A timer, not a process:
// nothing is kept alive.
func (b *Builder) Sleep(id string, d time.Duration) *Builder {
	if b.err != nil {
		return b
	}
	if millis(d) < 1 {
		return b.fail(sagat.Invalid("sleep %s needs a duration of at least 1 ms", id))
	}
	return b.push(node{"id": id, "type": "timer", "durationMs": millis(d)})
}

// WaitForEvent adds a wait for an event of a type whose correlation key is the value of
// correlationExpr (an expression over the run's data), or for the timeout.
func (b *Builder) WaitForEvent(id, eventType, correlationExpr string, timeout time.Duration, opts ...WaitOption) *Builder {
	if b.err != nil {
		return b
	}
	if eventType == "" || correlationExpr == "" {
		return b.fail(sagat.Invalid("waitForEvent %s needs an eventType and a correlationExpr", id))
	}
	if millis(timeout) < 1 {
		return b.fail(sagat.Invalid("waitForEvent %s needs a timeout of at least 1 ms", id))
	}
	n := node{"id": id, "type": "waitEvent", "eventType": eventType, "correlationExpr": correlationExpr, "timeoutMs": millis(timeout)}
	for _, opt := range opts {
		opt(n)
	}
	return b.push(n)
}

// InvokeChild adds the start of another workflow of the namespace, by name, and waits for it.
func (b *Builder) InvokeChild(id, workflow string, opts ...ChildOption) *Builder {
	if b.err != nil {
		return b
	}
	if workflow == "" {
		return b.fail(sagat.Invalid("invokeChild %s needs the name of a workflow", id))
	}
	n := node{"id": id, "type": "child", "workflowId": workflow}
	for _, opt := range opts {
		opt(n)
	}
	return b.push(n)
}

// Condition adds a decision over the run's data. It names both of its branches and has no next
// node.
func (b *Builder) Condition(id, expression, ifTrue, ifFalse string) *Builder {
	if b.err != nil {
		return b
	}
	if expression == "" {
		return b.fail(sagat.Invalid("condition %s needs an expression", id))
	}
	return b.push(node{"id": id, "type": "condition", "expression": expression, "ifTrue": ifTrue, "ifFalse": ifFalse})
}

// Switch adds an ordered decision that follows the first matching case, or its default target. It
// has no next node.
func (b *Builder) Switch(id string, cases []SwitchCase, defaultTarget string) *Builder {
	if b.err != nil {
		return b
	}
	if len(cases) < 1 || len(cases) > 32 {
		return b.fail(sagat.Invalid("switch %s needs between 1 and 32 cases", id))
	}
	if defaultTarget == "" {
		return b.fail(sagat.Invalid("switch %s needs a default target", id))
	}
	caseIDs := make(map[string]struct{}, len(cases))
	copied := make([]any, 0, len(cases))
	for _, item := range cases {
		if item.ID == "" {
			return b.fail(sagat.Invalid("switch %s has a case without an id", id))
		}
		if _, exists := caseIDs[item.ID]; exists {
			return b.fail(sagat.Invalid("switch %s uses case id %q twice", id, item.ID))
		}
		if item.When == "" {
			return b.fail(sagat.Invalid("switch %s case %q needs a when expression", id, item.ID))
		}
		if item.Target == "" {
			return b.fail(sagat.Invalid("switch %s case %q needs a target", id, item.ID))
		}
		caseIDs[item.ID] = struct{}{}
		copied = append(copied, map[string]any{"id": item.ID, "when": item.When, "target": item.Target})
	}
	return b.push(node{"id": id, "type": "switch", "cases": copied, "default": defaultTarget})
}

// ForEach invokes a named body once for every item captured from items. The operators, built with
// package ops, are applied once to that list when the collection is entered (design 042); none, the
// node has no operators. The server validates the chain.
func (b *Builder) ForEach(id, items, body, result string, maxItems, maxConcurrency int, operators ...ops.Operator) *Builder {
	if b.err != nil {
		return b
	}
	if items == "" || body == "" || result == "" {
		return b.fail(sagat.Invalid("forEach %s needs items, body and result expressions", id))
	}
	if maxItems < 1 || maxItems > 10000 {
		return b.fail(sagat.Invalid("forEach %s maxItems must be between 1 and 10000", id))
	}
	if maxConcurrency < 1 || maxConcurrency > 256 {
		return b.fail(sagat.Invalid("forEach %s maxConcurrency must be between 1 and 256", id))
	}
	n := node{"id": id, "type": "forEach", "items": items, "body": body, "result": result, "maxItems": maxItems, "maxConcurrency": maxConcurrency}
	if len(operators) > 0 {
		stages := make([]any, 0, len(operators))
		for position, operator := range operators {
			if operator.Name() == "" {
				return b.fail(sagat.Invalid("forEach %s operator %d is empty: build it with package ops", id, position))
			}
			stages = append(stages, operator.Stage())
		}
		n["operators"] = stages
	}
	return b.push(n)
}

// Map is value-returning collection authoring; it emits the same durable forEach node.
func (b *Builder) Map(id, items, body, result string, maxItems, maxConcurrency int, operators ...ops.Operator) *Builder {
	return b.ForEach(id, items, body, result, maxItems, maxConcurrency, operators...)
}

// While invokes a named body sequentially while a pre-test condition is true.
func (b *Builder) While(id, condition, body, initial, carry string, maxIterations int, timeout time.Duration, opts ...LoopOption) *Builder {
	return b.loop("while", id, condition, body, initial, carry, maxIterations, timeout, opts...)
}

// RepeatUntil invokes a named body once, then repeats it until a post-test condition is true.
func (b *Builder) RepeatUntil(id, condition, body, initial, carry string, maxIterations int, timeout time.Duration, opts ...LoopOption) *Builder {
	return b.loop("repeatUntil", id, condition, body, initial, carry, maxIterations, timeout, opts...)
}

// Approval waits for one authorized decision or for its deadline.
func (b *Builder) Approval(id string, policy ApprovalPolicy, timeout time.Duration, onApprove, onReject, onExpire string) *Builder {
	if b.err != nil {
		return b
	}
	principals := len(policy.Subjects) + len(policy.Roles)
	if principals < 1 || principals > 32 {
		return b.fail(sagat.Invalid("approval %s policy needs between 1 and 32 subjects and roles", id))
	}
	subjects := make([]any, 0, len(policy.Subjects))
	seenSubjects := make(map[string]struct{}, len(policy.Subjects))
	for _, subject := range policy.Subjects {
		if _, duplicate := seenSubjects[subject]; duplicate {
			return b.fail(sagat.Invalid("approval %s policy has a duplicate subject", id))
		}
		if strings.TrimSpace(subject) == "" || len(subject) > 255 ||
			strings.HasPrefix(strings.ToLower(subject), "system:") || strings.IndexFunc(subject, unicode.IsControl) >= 0 {
			return b.fail(sagat.Invalid("approval %s policy has an invalid subject", id))
		}
		seenSubjects[subject] = struct{}{}
		subjects = append(subjects, subject)
	}
	roles := make([]any, 0, len(policy.Roles))
	seenRoles := make(map[ApprovalRole]struct{}, len(policy.Roles))
	for _, role := range policy.Roles {
		if _, duplicate := seenRoles[role]; duplicate {
			return b.fail(sagat.Invalid("approval %s policy has a duplicate role", id))
		}
		if role != ApprovalAdmin && role != ApprovalDeveloper && role != ApprovalOperator {
			return b.fail(sagat.Invalid("approval %s policy has an unsupported role", id))
		}
		seenRoles[role] = struct{}{}
		roles = append(roles, string(role))
	}
	timeoutMs := millis(timeout)
	if timeoutMs < 1 || timeoutMs > 31622400000 {
		return b.fail(sagat.Invalid("approval %s timeoutMs must be between 1 and 31622400000", id))
	}
	if onApprove == "" {
		return b.fail(sagat.Invalid("approval %s needs onApprove", id))
	}
	if onReject == "" {
		return b.fail(sagat.Invalid("approval %s needs onReject", id))
	}
	if onExpire == "" {
		return b.fail(sagat.Invalid("approval %s needs onExpire", id))
	}
	policyNode := map[string]any{}
	if policy.Subjects != nil {
		policyNode["subjects"] = subjects
	}
	if policy.Roles != nil {
		policyNode["roles"] = roles
	}
	if policy.ExcludeInitiator != nil {
		policyNode["excludeInitiator"] = *policy.ExcludeInitiator
	}
	return b.push(node{
		"id": id, "type": "approval", "policy": policyNode, "timeoutMs": timeoutMs,
		"onApprove": onApprove, "onReject": onReject, "onExpire": onExpire,
	})
}

// ContinueAsNew closes this run and transfers explicitly selected values to its successor.
func (b *Builder) ContinueAsNew(id, input string, opts ...ContinuationOption) *Builder {
	if b.err != nil {
		return b
	}
	if input == "" {
		return b.fail(sagat.Invalid("continueAsNew %s needs an input expression", id))
	}
	n := node{"id": id, "type": "continueAsNew", "input": input}
	for _, opt := range opts {
		opt(n)
	}
	if state, present := n["state"]; present && state == "" {
		return b.fail(sagat.Invalid("continueAsNew %s state must be a non-empty expression", id))
	}
	return b.push(n)
}

func (b *Builder) loop(kind, id, condition, body, initial, carry string, maxIterations int, timeout time.Duration, opts ...LoopOption) *Builder {
	if b.err != nil {
		return b
	}
	if condition == "" || body == "" || initial == "" || carry == "" {
		return b.fail(sagat.Invalid("%s %s needs condition, body, initial and carry expressions", kind, id))
	}
	if maxIterations < 1 || maxIterations > 10000 {
		return b.fail(sagat.Invalid("%s %s maxIterations must be between 1 and 10000", kind, id))
	}
	timeoutMs := millis(timeout)
	if timeoutMs < 1 || timeoutMs > 31622400000 {
		return b.fail(sagat.Invalid("%s %s timeoutMs must be between 1 and 31622400000", kind, id))
	}
	n := node{
		"id": id, "type": kind, "condition": condition, "body": body, "initial": initial,
		"carry": carry, "maxIterations": maxIterations, "timeoutMs": timeoutMs,
	}
	for _, opt := range opts {
		opt(n)
	}
	if delay, present := n["delayMs"]; present {
		delayMs, valid := delay.(int64)
		if !valid || delayMs < 1 || delayMs > 31622400000 {
			return b.fail(sagat.Invalid("%s %s delayMs must be between 1 and 31622400000", kind, id))
		}
	}
	return b.push(n)
}

// Parallel adds branches that run at once: JoinAll waits for every one, JoinAny for the first. There
// are at least two, none empty.
func (b *Builder) Parallel(id string, join Join, branches ...*Builder) *Builder {
	if b.err != nil {
		return b
	}
	if len(branches) < 2 {
		return b.fail(sagat.Invalid("parallel %s needs at least two branches", id))
	}
	heads := make([]any, 0, len(branches))
	for _, branch := range branches {
		if branch == nil || len(branch.nodes) == 0 {
			if branch != nil && branch.err != nil {
				return b.fail(branch.err)
			}
			return b.fail(sagat.Invalid("parallel %s has an empty branch", id))
		}
		if branch.err != nil {
			return b.fail(branch.err)
		}
		heads = append(heads, branch.nodes[0]["id"])
	}
	b.push(node{"id": id, "type": "parallel", "branches": heads, "join": string(join)})
	if b.err == nil {
		b.embedded = append(b.embedded, branches...)
	}
	return b
}

// Saga adds a body that is compensated, in reverse order of completion, when it fails or the run is
// cancelled; a step in it names its undo with CompensateWith. The body holds no End.
func (b *Builder) Saga(id string, body *Builder, opts ...SagaOption) *Builder {
	if b.err != nil {
		return b
	}
	if body == nil || len(body.nodes) == 0 {
		if body != nil && body.err != nil {
			return b.fail(body.err)
		}
		return b.fail(sagat.Invalid("saga %s has an empty body", id))
	}
	if body.err != nil {
		return b.fail(body.err)
	}
	for _, n := range body.nodes {
		if n["type"] == "end" {
			return b.fail(sagat.Invalid("saga %s cannot hold an end node", id))
		}
	}
	n := node{"id": id, "type": "saga", "begin": body.nodes[0]["id"]}
	for _, opt := range opts {
		opt(n)
	}
	b.push(n)
	if b.err == nil {
		body.sagaID = id
		b.embedded = append(b.embedded, body)
	}
	return b
}

// End adds an explicit end of the flow, optionally with the expression of the run's output.
func (b *Builder) End(id string, opts ...EndOption) *Builder {
	if b.err != nil {
		return b
	}
	n := node{"id": id, "type": "end"}
	for _, opt := range opts {
		opt(n)
	}
	return b.push(n)
}

// Return closes a named body with its result. It is not a workflow terminal.
func (b *Builder) Return(id, result string) *Builder {
	if result == "" {
		return b.fail(sagat.Invalid("return %s needs a result expression", id))
	}
	return b.push(node{"id": id, "type": "return", "result": result})
}

// Body registers a closed body by name. The body is read when Build runs.
func (b *Builder) Body(name string, body *Builder) *Builder {
	if b.err != nil {
		return b
	}
	if name == "" {
		return b.fail(sagat.Invalid("a body needs a name"))
	}
	if body == nil {
		return b.fail(sagat.Invalid("body %q is empty", name))
	}
	if b.bodies == nil {
		b.bodies = map[string]*Builder{}
	}
	if _, exists := b.bodies[name]; exists {
		return b.fail(sagat.Invalid("the body %q is defined twice", name))
	}
	b.bodies[name] = body
	return b
}

// ---- the document

// flatten returns every node of the flow and of the flows inside it, in order, with next set: node i
// gets next = id of node i+1, except a branching node and an end (it ends);
// the last node of a flow has none.
func (b *Builder) flatten() []node {
	out := make([]node, 0, len(b.nodes))
	for i, n := range b.nodes {
		linked := node{}
		for key, value := range n {
			linked[key] = value
		}
		if i+1 < len(b.nodes) && linked["type"] != "condition" && linked["type"] != "switch" && linked["type"] != "approval" && linked["type"] != "continueAsNew" && linked["type"] != "end" && linked["type"] != "return" {
			if _, set := linked["next"]; !set {
				linked["next"] = b.nodes[i+1]["id"]
			}
		}
		out = append(out, linked)
	}
	for _, inner := range b.embedded {
		out = append(out, inner.flatten()...)
	}
	return out
}

// Build returns the document. It fails with VALIDATION_FAILED for what the server would refuse and
// the builder can see. The document is a fresh copy: changing it does not change the builder.
func (b *Builder) Build() (map[string]any, error) {
	if b.err != nil {
		return nil, b.err
	}
	// The flows inside are read now, not when they were joined: a step added to a branch or to a saga body
	// after the join is part of the document, and a mistake in it is raised here.
	if err := b.joinedErr(make(map[*Builder]bool), ""); err != nil {
		return nil, err
	}
	if len(b.nodes) == 0 {
		return nil, sagat.Invalid("a workflow needs at least one node")
	}
	nodes := b.flatten()
	for _, inner := range b.embedded {
		for _, n := range inner.flatten() {
			if n["type"] == "continueAsNew" {
				return nil, sagat.Invalid("continueAsNew is valid only in the top-level workflow")
			}
		}
	}
	hasContinuation := false
	for _, n := range b.nodes {
		hasContinuation = hasContinuation || n["type"] == "continueAsNew"
	}
	if hasContinuation && b.chainPolicy == nil {
		return nil, sagat.Invalid("a workflow with continueAsNew needs chainPolicy")
	}
	for _, n := range nodes {
		if n["type"] == "return" {
			return nil, sagat.Invalid("return is only valid in a named body")
		}
	}
	bodyNodes := make(map[string][]node, len(b.bodies))
	for name, body := range b.bodies {
		if body.err != nil {
			return nil, body.err
		}
		nested := body.flatten()
		if len(nested) == 0 {
			return nil, sagat.Invalid("body %q is empty", name)
		}
		returns := 0
		for _, n := range nested {
			if n["type"] == "end" {
				return nil, sagat.Invalid("body %q cannot hold an end node", name)
			}
			if n["type"] == "continueAsNew" {
				return nil, sagat.Invalid("continueAsNew is valid only in the top-level workflow")
			}
			if n["type"] == "return" {
				returns++
			}
		}
		if returns != 1 {
			return nil, sagat.Invalid("body %q needs exactly one return node", name)
		}
		bodyNodes[name] = nested
	}
	visiting := make(map[string]bool, len(bodyNodes))
	visited := make(map[string]bool, len(bodyNodes))
	var visitBody func(string) error
	visitBody = func(name string) error {
		if visiting[name] {
			return sagat.Invalid("body reference cycle is not allowed")
		}
		if visited[name] {
			return nil
		}
		visiting[name] = true
		for _, n := range bodyNodes[name] {
			kind, _ := n["type"].(string)
			if kind == "forEach" || kind == "while" || kind == "repeatUntil" {
				target, _ := n["body"].(string)
				if _, found := bodyNodes[target]; found {
					if err := visitBody(target); err != nil {
						return err
					}
				}
			}
		}
		visiting[name] = false
		visited[name] = true
		return nil
	}
	for name := range bodyNodes {
		if err := visitBody(name); err != nil {
			return nil, err
		}
	}
	validateScope := func(scope []node) error {
		local := make(map[string]struct{}, len(scope))
		for _, n := range scope {
			id := n["id"].(string)
			if _, seen := local[id]; seen {
				return sagat.Invalid("the node id %q is used twice", id)
			}
			local[id] = struct{}{}
		}
		reference := func(from, field string, target any) error {
			if name, ok := target.(string); ok {
				if _, found := local[name]; !found {
					return sagat.Invalid("%s.%s points at %q, which is not a node", from, field, name)
				}
			}
			return nil
		}
		for _, n := range scope {
			id := n["id"].(string)
			for _, field := range []string{"next", "onError", "onTimeout", "ifTrue", "ifFalse", "begin", "onApprove", "onReject", "onExpire"} {
				if err := reference(id, field, n[field]); err != nil {
					return err
				}
			}
			if branches, ok := n["branches"].([]any); ok {
				for _, branch := range branches {
					if err := reference(id, "branches", branch); err != nil {
						return err
					}
				}
			}
			if cases, ok := n["cases"].([]any); ok {
				for _, item := range cases {
					if err := reference(id, "cases", item.(map[string]any)["target"]); err != nil {
						return err
					}
				}
			}
			if err := reference(id, "default", n["default"]); err != nil {
				return err
			}
			kind, _ := n["type"].(string)
			if kind == "forEach" || kind == "while" || kind == "repeatUntil" {
				name, _ := n["body"].(string)
				if _, found := b.bodies[name]; !found {
					return sagat.Invalid("%s %s points at %q, which is not a body", kind, id, name)
				}
				if _, found := n["next"].(string); !found {
					return sagat.Invalid("%s %s needs a next node", kind, id)
				}
			}
		}
		return nil
	}
	if err := validateScope(nodes); err != nil {
		return nil, err
	}
	for _, nested := range bodyNodes {
		if err := validateScope(nested); err != nil {
			return nil, err
		}
	}
	metadata := map[string]any{"name": b.name}
	if b.description != nil {
		metadata["description"] = *b.description
	}
	if len(b.labels) > 0 {
		labels := make(map[string]any, len(b.labels))
		for key, value := range b.labels {
			labels[key] = value
		}
		metadata["labels"] = labels
	}
	list := make([]any, len(nodes))
	for i, n := range nodes {
		list[i] = n
	}
	document := map[string]any{
		"apiVersion": "sagat-octopus-orchestrator.io/v1",
		"kind":       "Workflow",
		"metadata":   metadata,
		"entrypoint": b.nodes[0]["id"],
		"nodes":      list,
	}
	if len(b.triggers) > 0 {
		triggers := make([]any, len(b.triggers))
		for i, t := range b.triggers {
			triggers[i] = t.document()
		}
		document["triggers"] = triggers
	}
	if b.input != nil {
		document["inputSchema"] = b.input
	}
	if b.output != nil {
		document["outputSchema"] = b.output
	}
	if b.limits != nil {
		document["limits"] = b.limits
	}
	if b.state != nil {
		document["state"] = clone(b.state)
	}
	if b.chainPolicy != nil {
		document["chainPolicy"] = map[string]any{
			"maxSegments": b.chainPolicy["maxSegments"],
			"timeoutMs":   b.chainPolicy["timeoutMs"],
		}
	}
	if len(bodyNodes) > 0 {
		bodies := make(map[string]any, len(bodyNodes))
		for name, nested := range bodyNodes {
			list := make([]any, len(nested))
			for i, n := range nested {
				list[i] = n
			}
			bodies[name] = map[string]any{"entrypoint": nested[0]["id"], "nodes": list}
		}
		document["bodies"] = bodies
	}
	// What cannot be written as JSON (a NaN in a schema, say) is refused here, not by the server.
	if _, err := jsonx.Encode(document); err != nil {
		return nil, err
	}
	return clone(document).(map[string]any), nil
}

// joinedErr validates live references before flattening. Track only the active
// path so independent uses of a flow still get the usual node identity checks.
func (b *Builder) joinedErr(active map[*Builder]bool, saga string) error {
	if b.err != nil {
		return b.err
	}
	if active[b] {
		return sagat.Invalid("joined flow cycle is not allowed")
	}
	active[b] = true
	defer delete(active, b)

	if b.sagaID != "" {
		saga = b.sagaID
	}
	if saga != "" {
		for _, n := range b.nodes {
			if n["type"] == "end" {
				return sagat.Invalid("saga %s cannot hold an end node", saga)
			}
		}
	}
	for _, inner := range b.embedded {
		if err := inner.joinedErr(active, saga); err != nil {
			return err
		}
	}
	for _, body := range b.bodies {
		if err := body.joinedErr(active, ""); err != nil {
			return err
		}
	}
	return nil
}

// clone copies the maps and slices of a document, so that the caller owns them. Values of other
// types (numbers, strings, a caller's own types) are immutable or the caller's.
func clone(value any) any {
	switch v := value.(type) {
	case map[string]any:
		out := make(map[string]any, len(v))
		for key, item := range v {
			out[key] = clone(item)
		}
		return out
	case []any:
		out := make([]any, len(v))
		for i, item := range v {
			out[i] = clone(item)
		}
		return out
	case []string:
		return append([]string(nil), v...)
	default:
		return value
	}
}

// JSON returns the canonical text of Build, RFC 8785: UTF-8, no insignificant whitespace, the keys of
// every object sorted by their UTF-16 code units, numbers as ECMAScript prints them. The same program
// writes byte-identical text in every SDK.
func (b *Builder) JSON() (string, error) {
	document, err := b.Build()
	if err != nil {
		return "", err
	}
	return CanonicalDocument(document)
}

// CanonicalDocument writes the canonical JSON of a built or locally edited workflow.
func CanonicalDocument(document map[string]any) (string, error) {
	text, err := jsonx.Canonical(document)
	if err != nil {
		return "", err
	}
	return string(text), nil
}

// RepinScript returns a local copy of a workflow JSON document with a new
// artifact on the specified root script. It does not publish the document.
func RepinScript(document map[string]any, stepID, expectedDigest, replacementDigest string) (map[string]any, error) {
	if !artifactDigestPattern.MatchString(expectedDigest) || !artifactDigestPattern.MatchString(replacementDigest) {
		return nil, sagat.Invalid("script needs a sha256 artifact digest")
	}
	result := clone(document).(map[string]any)
	target, err := rootNode(result, stepID)
	if err != nil {
		return nil, err
	}
	if target["type"] != "script" {
		return nil, sagat.Invalid("expected one root script node")
	}
	if target["artifactDigest"] != expectedDigest {
		return nil, sagat.Invalid("stale script artifact")
	}
	target["artifactDigest"] = replacementDigest
	return result, nil
}

func rootNode(document map[string]any, stepID string) (node, error) {
	nodes, _ := document["nodes"].([]any)
	var target node
	for _, raw := range nodes {
		n, ok := raw.(node)
		if !ok || n["id"] != stepID {
			continue
		}
		if target != nil {
			return nil, sagat.Invalid("expected one root node")
		}
		target = n
	}
	if target == nil || stepID == "" {
		return nil, sagat.Invalid("expected one root node")
	}
	return target, nil
}

// ActivityBinding is a snapshot of a linked root activity.
type ActivityBinding struct {
	Activity string
	Next     string
}

// ReadActivity reads one linked root activity without exposing mutable node data.
func ReadActivity(document map[string]any, stepID string) (ActivityBinding, error) {
	n, err := rootNode(document, stepID)
	if err != nil {
		return ActivityBinding{}, err
	}
	activity, _ := n["activity"].(string)
	next, _ := n["next"].(string)
	if n["type"] != "activity" || activity == "" || next == "" {
		return ActivityBinding{}, sagat.Invalid("expected a linked activity")
	}
	return ActivityBinding{Activity: activity, Next: next}, nil
}

// ReplaceActivity changes one activity name in a private copy of the draft.
func ReplaceActivity(document map[string]any, stepID, expectedActivity, replacementActivity string) (map[string]any, error) {
	result := clone(document).(map[string]any)
	n, err := rootNode(result, stepID)
	if err != nil {
		return nil, err
	}
	if n["type"] != "activity" || expectedActivity == "" || replacementActivity == "" {
		return nil, sagat.Invalid("expected activity names")
	}
	if n["activity"] != expectedActivity {
		return nil, sagat.Invalid("stale activity")
	}
	n["activity"] = replacementActivity
	return result, nil
}

// ReconnectStep moves an existing activity or script edge in a private copy of the draft.
func ReconnectStep(document map[string]any, stepID, expectedNext, replacementNext string) (map[string]any, error) {
	result := clone(document).(map[string]any)
	n, err := rootNode(result, stepID)
	if err != nil {
		return nil, err
	}
	if n["type"] != "activity" && n["type"] != "script" {
		return nil, sagat.Invalid("expected activity or script")
	}
	if expectedNext == "" || n["next"] != expectedNext {
		return nil, sagat.Invalid("stale successor")
	}
	if stepID == replacementNext {
		return nil, sagat.Invalid("self-link")
	}
	if _, err = rootNode(result, replacementNext); err != nil {
		return nil, err
	}
	n["next"] = replacementNext
	return result, nil
}
