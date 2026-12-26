package dev.sagatoctopusorchestrator.sdk.workflow;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ArrayNode;
import com.fasterxml.jackson.databind.node.JsonNodeFactory;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.sagatoctopusorchestrator.sdk.Json;
import dev.sagatoctopusorchestrator.sdk.SagatException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Builds the workflow IR ({@code workflow.schema.json}) without any side effect (SPEC section 7). {@link #build()}
 * returns the document and {@link #toJson()} its canonical text (UTF-8, keys sorted, no insignificant whitespace),
 * which is byte for byte the same in the five SDKs for the same program.
 *
 * <p>Mistakes the builder can see (a duplicate id, an empty flow, a bad name, a reference to a node that does not
 * exist) are {@code VALIDATION_FAILED} errors raised when the node is added or when {@link #build()} runs, not when the
 * server refuses the document.
 */
public final class WorkflowBuilder {
    /** Return a local copy with a new build for one root script. No publication. */
    public static ObjectNode repinScript(ObjectNode document, String stepId, String expectedDigest,
            String replacementDigest) {
        if (expectedDigest == null || replacementDigest == null
                || !Flow.ARTIFACT_DIGEST.matcher(expectedDigest).matches()
                || !Flow.ARTIFACT_DIGEST.matcher(replacementDigest).matches()) {
            throw SagatException.invalid("script needs a sha256 artifact digest");
        }
        ObjectNode result = copyDocument(document);
        ObjectNode target = rootNode(result, stepId);
        if (!"script".equals(target.path("type").textValue())) {
            throw SagatException.invalid("expected one root script node");
        }
        if (!expectedDigest.equals(target.path("artifactDigest").textValue())) {
            throw SagatException.invalid("stale script artifact");
        }
        target.put("artifactDigest", replacementDigest);
        return result;
    }

    private static ObjectNode copyDocument(ObjectNode document) {
        if (document == null) {
            throw SagatException.invalid("expected workflow document");
        }
        return document.deepCopy();
    }

    private static ObjectNode rootNode(ObjectNode document, String stepId) {
        if (document == null || !document.path("nodes").isArray() || stepId == null || stepId.isEmpty()) {
            throw SagatException.invalid("expected root nodes and a step id");
        }
        ObjectNode target = null;
        for (JsonNode entry : document.path("nodes")) {
            if (entry instanceof ObjectNode node && stepId.equals(node.path("id").textValue())) {
                if (target != null) {
                    throw SagatException.invalid("expected one root node");
                }
                target = node;
            }
        }
        if (target == null) {
            throw SagatException.invalid("expected one root node");
        }
        return target;
    }

    /** A snapshot of a linked root activity. */
    public record ActivityBinding(String activity, String next) {}

    /** Read a linked root activity without exposing mutable node data. */
    public static ActivityBinding readActivity(ObjectNode document, String stepId) {
        ObjectNode node = rootNode(document, stepId);
        String activity = node.path("activity").textValue();
        String next = node.path("next").textValue();
        if (!"activity".equals(node.path("type").textValue())
                || activity == null || activity.isEmpty() || next == null || next.isEmpty()) {
            throw SagatException.invalid("expected a linked activity");
        }
        return new ActivityBinding(activity, next);
    }

    /** Change one activity name in a private copy of the draft. */
    public static ObjectNode replaceActivity(ObjectNode document, String stepId, String expectedActivity,
            String replacementActivity) {
        ObjectNode result = copyDocument(document);
        ObjectNode node = rootNode(result, stepId);
        if (!"activity".equals(node.path("type").textValue()) || expectedActivity == null || expectedActivity.isEmpty()
                || replacementActivity == null || replacementActivity.isEmpty()) {
            throw SagatException.invalid("expected activity names");
        }
        if (!expectedActivity.equals(node.path("activity").textValue())) {
            throw SagatException.invalid("stale activity");
        }
        node.put("activity", replacementActivity);
        return result;
    }

    /** Move one existing activity or script edge in a private copy of the draft. */
    public static ObjectNode reconnectStep(ObjectNode document, String stepId, String expectedNext,
            String replacementNext) {
        ObjectNode result = copyDocument(document);
        ObjectNode node = rootNode(result, stepId);
        String kind = node.path("type").textValue();
        if (!"activity".equals(kind) && !"script".equals(kind)) {
            throw SagatException.invalid("expected activity or script");
        }
        if (expectedNext == null || expectedNext.isEmpty() || !expectedNext.equals(node.path("next").textValue())) {
            throw SagatException.invalid("stale successor");
        }
        if (stepId.equals(replacementNext)) {
            throw SagatException.invalid("self-link");
        }
        rootNode(result, replacementNext);
        node.put("next", replacementNext);
        return result;
    }

    private static final Pattern NAME = Pattern.compile("^[a-z][a-z0-9-]{2,63}$");
    private static final JsonNodeFactory F = JsonNodeFactory.instance;

    private final String name;
    private final Flow body = new Flow();
    private final Map<String, String> labels = new LinkedHashMap<>();
    private final List<Trigger> triggers = new ArrayList<>();
    private final Map<String, Flow> bodies = new LinkedHashMap<>();
    private String description;
    private JsonNode inputSchema;
    private JsonNode outputSchema;
    private ObjectNode state;
    private ObjectNode limits;
    private ChainPolicy chainPolicy;

    private WorkflowBuilder(String name) {
        if (name == null || !NAME.matcher(name).matches()) {
            throw SagatException.invalid("a workflow name is lower case letters, digits and dashes, 3 to 64: \"" + name + "\"");
        }
        this.name = name;
    }

    /** Starts a workflow definition. */
    public static WorkflowBuilder named(String name) {
        return new WorkflowBuilder(name);
    }

    public WorkflowBuilder description(String text) {
        this.description = text;
        return this;
    }

    public WorkflowBuilder label(String key, String value) {
        labels.put(key, value);
        return this;
    }

    public WorkflowBuilder trigger(Trigger trigger) {
        triggers.add(trigger);
        return this;
    }

    /** A JSON Schema for the run's input (a map or a {@code JsonNode}). */
    public WorkflowBuilder inputSchema(Object schema) {
        this.inputSchema = objectOrThrow(schema, "inputSchema");
        return this;
    }

    public WorkflowBuilder outputSchema(Object schema) {
        this.outputSchema = objectOrThrow(schema, "outputSchema");
        return this;
    }

    /** Lowers the workflow instance and nesting ceilings. */
    public WorkflowBuilder limits(WorkflowLimits value) {
        if (value == null) {
            throw SagatException.invalid("limits are required");
        }
        if (value.maxInstances() != null && (value.maxInstances() < 1 || value.maxInstances() > 100_000)) {
            throw SagatException.invalid("limits maxInstances must be between 1 and 100000");
        }
        if (value.maxDepth() != null && (value.maxDepth() < 1 || value.maxDepth() > 8)) {
            throw SagatException.invalid("limits maxDepth must be between 1 and 8");
        }
        limits = F.objectNode();
        if (value.maxInstances() != null) limits.put("maxInstances", value.maxInstances());
        if (value.maxDepth() != null) limits.put("maxDepth", value.maxDepth());
        return this;
    }

    /** Declares bounded business state without enabling operation transport or runtime execution. */
    public WorkflowBuilder state(StateDefinition definition) {
        this.state = StateDefinitionValidator.build(definition);
        return this;
    }

    /** Sets the finite lifetime shared by every run in a continuation chain. */
    public WorkflowBuilder chainPolicy(ChainPolicy policy) {
        if (policy == null || policy.maxSegments() < 1 || policy.maxSegments() > 10_000) {
            throw SagatException.invalid("chainPolicy maxSegments must be between 1 and 10000");
        }
        if (policy.timeout() == null || policy.timeout().isNegative() || policy.timeout().isZero()
                || policy.timeout().getNano() % 1_000_000 != 0
                || policy.timeout().compareTo(Duration.ofMillis(31_622_400_000L)) > 0) {
            throw SagatException.invalid("chainPolicy timeoutMs must be between 1 and 31622400000");
        }
        this.chainPolicy = policy;
        return this;
    }

    /** Registers a closed body by name. The body is read when {@link #build()} runs. */
    public WorkflowBuilder body(String name, Flow definition) {
        if (name == null || name.isEmpty()) {
            throw SagatException.invalid("a body needs a name");
        }
        if (definition == null) {
            throw SagatException.invalid("body \"" + name + "\" is empty");
        }
        if (bodies.putIfAbsent(name, definition) != null) {
            throw SagatException.invalid("the body \"" + name + "\" is defined twice");
        }
        return this;
    }

    private static JsonNode objectOrThrow(Object schema, String what) {
        JsonNode node = Json.toTree(schema);
        if (!node.isObject()) {
            throw SagatException.invalid(what + " is a JSON object");
        }
        return node;
    }

    /** Adds the nodes of a flow, in order, after the ones the workflow has; the flow is not changed. */
    public WorkflowBuilder append(Flow flow) {
        body.appendAll(flow);
        return this;
    }

    // The flow methods, on the top flow of the workflow.

    public WorkflowBuilder step(String id, String activity) {
        body.step(id, activity);
        return this;
    }

    public WorkflowBuilder step(String id, String activity, StepOptions options) {
        body.step(id, activity, options);
        return this;
    }

    /** A managed database operation. Credentials are resolved only by the dedicated executor. */
    public WorkflowBuilder database(String id, DatabaseOptions options) {
        body.database(id, options);
        return this;
    }

    /** An append to an Iceberg table. The lake runner resolves the connection; no credential appears in the workflow. */
    public WorkflowBuilder icebergWrite(String id, IcebergWriteOptions options) {
        body.icebergWrite(id, options);
        return this;
    }

    public WorkflowBuilder sleep(String id, Duration duration) {
        body.sleep(id, duration);
        return this;
    }

    public WorkflowBuilder sleepMs(String id, long durationMs) {
        body.sleepMs(id, durationMs);
        return this;
    }

    public WorkflowBuilder script(String id, String artifactDigest, ScriptOptions options) {
        body.script(id, artifactDigest, options);
        return this;
    }

    public WorkflowBuilder waitForEvent(String id, WaitForEventOptions options) {
        body.waitForEvent(id, options);
        return this;
    }

    public WorkflowBuilder invokeChild(String id, String workflow) {
        body.invokeChild(id, workflow);
        return this;
    }

    public WorkflowBuilder invokeChild(String id, String workflow, ChildOptions options) {
        body.invokeChild(id, workflow, options);
        return this;
    }

    public WorkflowBuilder condition(String id, String expression, String ifTrue, String ifFalse) {
        body.condition(id, expression, ifTrue, ifFalse);
        return this;
    }

    public WorkflowBuilder switchCase(String id, List<SwitchCase> cases, String defaultTarget) {
        body.switchCase(id, cases, defaultTarget);
        return this;
    }

    public WorkflowBuilder forEach(String id, String items, String bodyName, String result, CollectionOptions options) {
        body.forEach(id, items, bodyName, result, options);
        return this;
    }

    public WorkflowBuilder map(String id, String items, String bodyName, String result, CollectionOptions options) {
        body.map(id, items, bodyName, result, options);
        return this;
    }

    /** {@link Flow#forEach(String, String, String, String, CollectionOptions, Operators)} on the top flow. */
    public WorkflowBuilder forEach(String id, String items, String bodyName, String result, CollectionOptions options,
            Operators operators) {
        body.forEach(id, items, bodyName, result, options, operators);
        return this;
    }

    /** {@link Flow#map(String, String, String, String, CollectionOptions, Operators)} on the top flow. */
    public WorkflowBuilder map(String id, String items, String bodyName, String result, CollectionOptions options,
            Operators operators) {
        body.map(id, items, bodyName, result, options, operators);
        return this;
    }

    public WorkflowBuilder whileLoop(String id, String condition, String bodyName, String initial, String carry, LoopOptions options) {
        body.whileLoop(id, condition, bodyName, initial, carry, options);
        return this;
    }

    public WorkflowBuilder repeatUntil(String id, String condition, String bodyName, String initial, String carry, LoopOptions options) {
        body.repeatUntil(id, condition, bodyName, initial, carry, options);
        return this;
    }

    public WorkflowBuilder approval(String id, ApprovalOptions options) {
        body.approval(id, options);
        return this;
    }

    public WorkflowBuilder continueAsNew(String id, String input) {
        body.continueAsNew(id, input);
        return this;
    }

    public WorkflowBuilder continueAsNew(String id, String input, String state) {
        body.continueAsNew(id, input, state);
        return this;
    }

    public WorkflowBuilder parallel(String id, Flow.Join join, List<Flow> branches) {
        body.parallel(id, join, branches);
        return this;
    }

    public WorkflowBuilder parallel(String id, Flow.Join join, Flow... branches) {
        body.parallel(id, join, branches);
        return this;
    }

    public WorkflowBuilder saga(String id, SagaOptions options, Flow sagaBody) {
        body.saga(id, options, sagaBody);
        return this;
    }

    public WorkflowBuilder end(String id) {
        body.end(id);
        return this;
    }

    public WorkflowBuilder end(String id, String outputExpr) {
        body.end(id, outputExpr);
        return this;
    }

    /** The document. Raises {@code VALIDATION_FAILED} for what the server would refuse and the builder can see. */
    public ObjectNode build() {
        if (body.isEmpty()) {
            throw SagatException.invalid("a workflow needs at least one node");
        }
        List<ObjectNode> nodes = body.flatten();
        if (body.hasNestedKind("continueAsNew")) {
            throw SagatException.invalid("continueAsNew is valid only in the top-level workflow");
        }
        if (body.hasOwnKind("continueAsNew") && chainPolicy == null) {
            throw SagatException.invalid("a workflow with continueAsNew needs chainPolicy");
        }
        if (nodes.stream().anyMatch(node -> "return".equals(node.path("type").textValue()))) {
            throw SagatException.invalid("return is only valid in a named body");
        }
        Map<String, List<ObjectNode>> bodyNodes = new LinkedHashMap<>();
        for (Map.Entry<String, Flow> entry : bodies.entrySet()) {
            List<ObjectNode> nested = entry.getValue().flatten();
            if (nested.isEmpty()) {
                throw SagatException.invalid("body \"" + entry.getKey() + "\" is empty");
            }
            if (nested.stream().anyMatch(node -> "end".equals(node.path("type").textValue()))) {
                throw SagatException.invalid("body \"" + entry.getKey() + "\" cannot hold an end node");
            }
            if (nested.stream().anyMatch(node -> "continueAsNew".equals(node.path("type").textValue()))) {
                throw SagatException.invalid("continueAsNew is valid only in the top-level workflow");
            }
            if (nested.stream().filter(node -> "return".equals(node.path("type").textValue())).count() != 1) {
                throw SagatException.invalid("body \"" + entry.getKey() + "\" needs exactly one return node");
            }
            bodyNodes.put(entry.getKey(), nested);
        }
        validateBodyReferences(bodyNodes);
        validateScope(nodes);
        bodyNodes.values().forEach(this::validateScope);
        ObjectNode metadata = F.objectNode();
        metadata.put("name", name);
        if (description != null) {
            metadata.put("description", description);
        }
        if (!labels.isEmpty()) {
            ObjectNode labelNode = metadata.putObject("labels");
            labels.forEach(labelNode::put);
        }
        ObjectNode document = F.objectNode();
        document.put("apiVersion", "sagat-octopus-orchestrator.io/v1");
        document.put("kind", "Workflow");
        document.set("metadata", metadata);
        document.put("entrypoint", body.firstId());
        ArrayNode nodeArray = document.putArray("nodes");
        nodes.forEach(nodeArray::add);
        if (!triggers.isEmpty()) {
            ArrayNode triggerArray = document.putArray("triggers");
            triggers.forEach(trigger -> triggerArray.add(trigger.toJson()));
        }
        if (inputSchema != null) {
            document.set("inputSchema", inputSchema.deepCopy());
        }
        if (outputSchema != null) {
            document.set("outputSchema", outputSchema.deepCopy());
        }
        if (limits != null) {
            document.set("limits", limits.deepCopy());
        }
        if (state != null) {
            document.set("state", state.deepCopy());
        }
        if (chainPolicy != null) {
            ObjectNode policy = document.putObject("chainPolicy");
            policy.put("maxSegments", chainPolicy.maxSegments());
            policy.put("timeoutMs", chainPolicy.timeout().toMillis());
        }
        if (!bodyNodes.isEmpty()) {
            ObjectNode bodyObject = document.putObject("bodies");
            bodyNodes.forEach((bodyName, nested) -> {
                ObjectNode bodyDocument = bodyObject.putObject(bodyName);
                bodyDocument.put("entrypoint", nested.get(0).path("id").textValue());
                ArrayNode nestedArray = bodyDocument.putArray("nodes");
                nested.forEach(nestedArray::add);
            });
        }
        return document;
    }

    private static void validateBodyReferences(Map<String, List<ObjectNode>> bodyNodes) {
        Set<String> visiting = new HashSet<>();
        Set<String> visited = new HashSet<>();
        for (String bodyName : bodyNodes.keySet()) {
            visitBody(bodyName, bodyNodes, visiting, visited);
        }
    }

    private static void visitBody(
            String bodyName,
            Map<String, List<ObjectNode>> bodyNodes,
            Set<String> visiting,
            Set<String> visited) {
        if (!visiting.add(bodyName)) {
            throw SagatException.invalid("body reference cycle is not allowed");
        }
        if (visited.contains(bodyName)) {
            visiting.remove(bodyName);
            return;
        }
        for (ObjectNode node : bodyNodes.get(bodyName)) {
            String kind = node.path("type").textValue();
            String target = node.path("body").textValue();
            if (("forEach".equals(kind) || "while".equals(kind) || "repeatUntil".equals(kind))
                    && bodyNodes.containsKey(target)) {
                visitBody(target, bodyNodes, visiting, visited);
            }
        }
        visiting.remove(bodyName);
        visited.add(bodyName);
    }

    private void validateScope(List<ObjectNode> nodes) {
        Set<String> localIds = new HashSet<>();
        for (ObjectNode node : nodes) {
            String id = node.path("id").textValue();
            if (!localIds.add(id)) {
                throw SagatException.invalid("the node id \"" + id + "\" is used twice");
            }
        }
        for (ObjectNode node : nodes) {
            String id = node.path("id").textValue();
            for (String field : new String[] {"next", "onError", "onTimeout", "ifTrue", "ifFalse", "begin", "onApprove", "onReject", "onExpire"}) {
                reference(localIds, id, field, node.get(field));
            }
            JsonNode branches = node.get("branches");
            if (branches != null && branches.isArray()) {
                branches.forEach(branch -> reference(localIds, id, "branches", branch));
            }
            JsonNode cases = node.get("cases");
            if (cases != null && cases.isArray()) {
                cases.forEach(item -> reference(localIds, id, "cases", item.get("target")));
            }
            reference(localIds, id, "default", node.get("default"));
            String kind = node.path("type").textValue();
            if ("forEach".equals(kind) || "while".equals(kind) || "repeatUntil".equals(kind)) {
                String bodyName = node.path("body").textValue();
                if (!bodies.containsKey(bodyName)) {
                    throw SagatException.invalid(kind + " " + id + " points at \"" + bodyName + "\", which is not a body");
                }
                if (!node.has("next")) {
                    throw SagatException.invalid(kind + " " + id + " needs a next node");
                }
            }
        }
    }

    private static void reference(Set<String> ids, String from, String field, JsonNode target) {
        if (target != null && target.isTextual() && !ids.contains(target.textValue())) {
            throw SagatException.invalid(from + "." + field + " points at \"" + target.textValue() + "\", which is not a node");
        }
    }

    /** The canonical text of {@link #build()}: keys sorted, no whitespace. */
    public String toJson() {
        return Json.canonical(build());
    }
}
