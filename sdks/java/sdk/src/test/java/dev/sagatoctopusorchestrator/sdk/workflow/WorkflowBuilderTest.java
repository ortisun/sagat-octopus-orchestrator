package dev.sagatoctopusorchestrator.sdk.workflow;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import dev.sagatoctopusorchestrator.sdk.ErrorCode;
import dev.sagatoctopusorchestrator.sdk.Json;
import dev.sagatoctopusorchestrator.sdk.SagatException;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;

/** The builders of the IR (mirrors workflow.test.ts). */
class WorkflowBuilderTest {
    private static JsonNode json(String text) {
        return Json.parse(text);
    }

    /** Equal as JSON documents: the numbers 100 and 100L are the same number, and the order of the keys is not compared. */
    private static void same(JsonNode expected, JsonNode actual) {
        assertEquals(Json.canonical(expected), Json.canonical(actual));
    }

    private static WorkflowBuilder workflow(String name) {
        return WorkflowBuilder.named(name);
    }

    @Test
    void localActivityEdits() {
        ObjectNode doc = workflow("edit-flow").step("a", "old")
                .script("s", "sha256:" + "a".repeat(64), ScriptOptions.create()).end("end").build();
        doc.putObject("future").put("v", 1);
        var before = WorkflowBuilder.readActivity(doc, "a");
        var changed = WorkflowBuilder.replaceActivity(doc, "a", before.activity(), "new");
        var moved = WorkflowBuilder.reconnectStep(changed, "a", before.next(), "end");
        var after = WorkflowBuilder.readActivity(moved, "a");
        assertEquals("new", after.activity());
        assertEquals("end", after.next());
        assertEquals(before, WorkflowBuilder.readActivity(doc, "a"));
        assertFalse(moved.get("future") == doc.get("future"));
        refused(() -> WorkflowBuilder.replaceActivity(changed, "a", "old", "new"), "stale");
        refused(() -> WorkflowBuilder.replaceActivity(doc, "s", "old", "new"), "activity");
        refused(() -> WorkflowBuilder.reconnectStep(moved, "a", "s", "end"), "stale");
        doc.withArray("nodes").addObject().put("id", "end");
        for (String target : List.of("a", "missing", "end")) {
            refused(() -> WorkflowBuilder.reconnectStep(doc, "a", "s", target), "root|self");
        }
    }

    @Test
    void repinIsLocalAndRefusesStaleBindings() {
        String before = "sha256:" + "a".repeat(64);
        String after = "sha256:" + "b".repeat(64);
        ObjectNode doc = workflow("edit-flow").script("s", before, ScriptOptions.create()).build();
        doc.putObject("future").put("v", 1);
        ObjectNode edited = WorkflowBuilder.repinScript(doc, "s", before, after);
        assertEquals(doc.toString().replace(before, after), edited.toString());
        assertEquals(before, doc.path("nodes").path(0).path("artifactDigest").textValue());
        refused(() -> WorkflowBuilder.repinScript(edited, "s", before, after), "stale");
    }

    @Test
    void classifiedResultSchemasAndWorkflowLimitsUseTheirTypedCarriers() {
        JsonNode schema = json("{\"type\":\"object\",\"x-sagat-classification\":\"internal\",\"properties\":{\"value\":{\"type\":\"string\"}}}");
        JsonNode document = workflow("classified-flow").limits(new WorkflowLimits(23, 4)).outputSchema(schema)
                .step("a", "act.a", StepOptions.create().outputSchema(schema))
                .script("s", "sha256:" + "0".repeat(64), ScriptOptions.create().outputSchema(schema))
                .waitForEvent("w", WaitForEventOptions.of("done", "input.id", 10).outputSchema(schema))
                .invokeChild("c", "child-flow", ChildOptions.create().outputSchema(schema)).end("done").build();
        same(json("{\"maxInstances\":23,\"maxDepth\":4}"), document.get("limits"));
        for (int i = 0; i < 4; i++) same(schema, document.get("nodes").get(i).get("outputSchema"));
    }

    @Test
    void aChainOfStepsIsLinkedInOrderAndStartsAtTheFirst() {
        JsonNode doc = workflow("order-flow")
                .description("charges and ships")
                .step("charge", "payments.charge", StepOptions.create().retry(RetryOptions.create().maxAttempts(3).strategy(RetryOptions.Strategy.EXPONENTIAL).initialDelayMs(100).maxDelayMs(1000).jitter(true)))
                .sleepMs("pause", 1500)
                .step("ship", "shipping.ship")
                .build();
        assertEquals("charge", doc.get("entrypoint").textValue());
        same(json("{\"name\":\"order-flow\",\"description\":\"charges and ships\"}"), doc.get("metadata"));
        same(json("[{\"id\":\"charge\",\"type\":\"activity\",\"activity\":\"payments.charge\",\"retry\":{\"maxAttempts\":3,\"strategy\":\"exponential\",\"initialDelayMs\":100,\"maxDelayMs\":1000,\"jitter\":true},\"next\":\"pause\"},"
                        + "{\"id\":\"pause\",\"type\":\"timer\",\"durationMs\":1500,\"next\":\"ship\"},"
                        + "{\"id\":\"ship\",\"type\":\"activity\",\"activity\":\"shipping.ship\"}]"),
                doc.get("nodes"));
    }

    @Test
    void absentOptionsAreLeftOutAndNeverNull() {
        JsonNode doc = workflow("plain-flow").step("a", "act.a", StepOptions.create()).build();
        same(json("[{\"id\":\"a\",\"type\":\"activity\",\"activity\":\"act.a\"}]"), doc.get("nodes"));
        assertFalse(doc.has("triggers") || doc.has("inputSchema") || doc.has("outputSchema"));
        same(json("{\"name\":\"plain-flow\"}"), doc.get("metadata"));
    }

    @Test
    void compensationReconciliationAndTheOtherStepOptionsAreWrittenAsTheSchemaNamesThem() {
        JsonNode doc = workflow("saga-flow")
                .step("reserve", "limit.reserve", StepOptions.create()
                        .compensateWith("limit.release")
                        .reconcileWith("limit.lookup")
                        .idempotencyTemplate("reserve:${run.id}")
                        .secrets(List.of("payments-key"))
                        .compensationRetry(RetryOptions.create().maxAttempts(5))
                        .compensationTimeoutMs(10000)
                        .highRisk(true)
                        .irreversible(false)
                        .timeoutMs(2500)
                        .onError("reserve"))
                .build();
        same(json("{\"id\":\"reserve\",\"type\":\"activity\",\"activity\":\"limit.reserve\",\"compensateWith\":\"limit.release\",\"reconcileWith\":\"limit.lookup\","
                        + "\"idempotencyTemplate\":\"reserve:${run.id}\",\"secrets\":[\"payments-key\"],\"compensationRetry\":{\"maxAttempts\":5},"
                        + "\"compensationTimeoutMs\":10000,\"highRisk\":true,\"irreversible\":false,\"timeoutMs\":2500,\"onError\":\"reserve\"}"),
                doc.get("nodes").get(0));
    }

    @Test
    void aParallelListsTheFirstNodeOfEachBranchAndContinuesWithTheNextNodeOfItsFlow() {
        JsonNode doc = workflow("fan-out")
                .parallel("split", Flow.Join.ALL,
                        Flow.create().step("card", "pay.card").step("card-2", "pay.card2"),
                        Flow.create().step("stock", "stock.hold"))
                .step("done", "order.done")
                .build();
        same(json("[{\"id\":\"split\",\"type\":\"parallel\",\"branches\":[\"card\",\"stock\"],\"join\":\"all\",\"next\":\"done\"},"
                        + "{\"id\":\"done\",\"type\":\"activity\",\"activity\":\"order.done\"},"
                        + "{\"id\":\"card\",\"type\":\"activity\",\"activity\":\"pay.card\",\"next\":\"card-2\"},"
                        + "{\"id\":\"card-2\",\"type\":\"activity\",\"activity\":\"pay.card2\"},"
                        + "{\"id\":\"stock\",\"type\":\"activity\",\"activity\":\"stock.hold\"}]"),
                doc.get("nodes"));
    }

    @Test
    void aSagaBeginsAtItsBodyHoldsNoEndAndContinuesWithTheNextNodeOfItsFlow() {
        JsonNode doc = workflow("saga-flow")
                .saga("tx",
                        SagaOptions.create().onCompensationFailure(SagaOptions.OnCompensationFailure.FAIL).cancelPolicy(SagaOptions.CancelPolicy.ABORT_NO_COMPENSATION),
                        Flow.create().step("reserve", "a.reserve", StepOptions.create().compensateWith("a.release")).step("submit", "a.submit"))
                .step("notify", "a.notify")
                .build();
        same(json("{\"id\":\"tx\",\"type\":\"saga\",\"begin\":\"reserve\",\"onCompensationFailure\":\"fail\",\"cancelPolicy\":\"abort_no_compensation\",\"next\":\"notify\"}"),
                doc.get("nodes").get(0));
        assertEquals(List.of("tx", "notify", "reserve", "submit"), doc.get("nodes").findValuesAsText("id"));
    }

    @Test
    void anEndAddedToASagaBodyAfterItWasJoinedIsRefusedByBuild() {
        Flow body = Flow.create().step("reserve", "a.reserve", StepOptions.create().compensateWith("a.release"));
        WorkflowBuilder builder = workflow("late-saga-end").saga("tx", SagaOptions.create(), body).step("notify", "a.notify");
        body.end("late-end");

        SagatException error = assertThrows(SagatException.class, builder::build);
        assertEquals(ErrorCode.VALIDATION_FAILED, error.code());
        assertTrue(error.getMessage().contains("end node"), error.getMessage());
    }

    @Test
    void anIndirectJoinedFlowCycleIsAValidationError() {
        Flow first = Flow.create().step("first", "a.first");
        Flow second = Flow.create().step("second", "a.second");
        Flow third = Flow.create().step("third", "a.third");
        first.parallel("first-join", Flow.Join.ALL, second, Flow.create().step("first-side", "a.first-side"));
        second.parallel("second-join", Flow.Join.ALL, third, Flow.create().step("second-side", "a.second-side"));

        SagatException error = assertThrows(SagatException.class, () ->
                third.parallel("third-join", Flow.Join.ALL, first, Flow.create().step("third-side", "a.third-side")));

        assertEquals(ErrorCode.VALIDATION_FAILED, error.code());
    }

    @Test
    void aBuiltDocumentOwnsNestedRetryValues() {
        WorkflowBuilder builder = workflow("owned-build")
                .step("attempt", "a.attempt", StepOptions.create().retry(RetryOptions.create().maxAttempts(2)));
        ObjectNode firstRetry = (ObjectNode) builder.build().path("nodes").get(0).path("retry");
        firstRetry.put("maxAttempts", 9);

        JsonNode secondRetry = builder.build().path("nodes").get(0).path("retry");
        same(json("{\"maxAttempts\":2}"), secondRetry);
    }

    @Test
    void waitForAnEventInvokeAChildDecideAndEnd() {
        JsonNode doc = workflow("mixed-flow")
                .waitForEvent("paid", WaitForEventOptions.of("payment.confirmed", "input.orderId", 60000).onTimeout("cancel").lookbackMs(1000))
                .invokeChild("ship", "shipping-flow", ChildOptions.create().version(2).cancelPolicy(ChildOptions.CancelPolicy.DETACH).input("input.order"))
                .condition("big", "input.amount > 100", "review", "cancel")
                .step("review", "order.review", StepOptions.create().onError("cancel"))
                .step("cancel", "order.cancel")
                .end("done", "steps.ship.output")
                .build();
        JsonNode nodes = doc.get("nodes");
        assertFalse(nodes.get(2).has("next"), "a condition names both branches and has no next");
        same(json("{\"id\":\"paid\",\"type\":\"waitEvent\",\"eventType\":\"payment.confirmed\",\"correlationExpr\":\"input.orderId\",\"timeoutMs\":60000,\"onTimeout\":\"cancel\",\"lookbackMs\":1000,\"next\":\"ship\"}"),
                nodes.get(0));
        same(json("{\"id\":\"ship\",\"type\":\"child\",\"workflowId\":\"shipping-flow\",\"version\":2,\"cancelPolicy\":\"detach\",\"input\":\"input.order\",\"next\":\"big\"}"),
                nodes.get(1));
        same(json("{\"id\":\"done\",\"type\":\"end\",\"outputExpr\":\"steps.ship.output\"}"), nodes.get(5));
        assertEquals("done", nodes.get(4).get("next").textValue(), "the node before an end links to it");
    }

    @Test
    void aSwitchKeepsCaseOrderCopiesItsCasesAndHasNoImplicitNext() {
        List<SwitchCase> cases = new java.util.ArrayList<>(List.of(
                new SwitchCase("nonnegative", "input.amount >= 0", "positive"),
                new SwitchCase("one", "input.amount == 1", "also-positive")));
        WorkflowBuilder builder = workflow("switch-flow")
                .switchCase("route", cases, "fallback")
                .step("positive", "amount.positive")
                .step("also-positive", "amount.also-positive")
                .step("fallback", "amount.fallback");
        cases.set(0, new SwitchCase("tampered", "false", "tampered"));

        JsonNode node = builder.build().path("nodes").get(0);
        same(json("{" +
                        "\"id\":\"route\",\"type\":\"switch\",\"cases\":[" +
                        "{\"id\":\"nonnegative\",\"when\":\"input.amount >= 0\",\"target\":\"positive\"}," +
                        "{\"id\":\"one\",\"when\":\"input.amount == 1\",\"target\":\"also-positive\"}]," +
                        "\"default\":\"fallback\"}"), node);
        assertFalse(node.has("next"));
        workflow("local-case-ids")
                .switchCase("first", List.of(new SwitchCase("same", "true", "done")), "done")
                .switchCase("second", List.of(new SwitchCase("same", "false", "done")), "done")
                .end("done")
                .build();
    }

    @Test
    void collectionsUseNamedBodiesAndMapWritesTheSameForEachNode() throws Exception {
        Flow line = Flow.body().step("price", "line.price").returnValue("return", "steps.price.output");
        Flow tax = Flow.body().step("price", "tax.price").returnValue("return", "steps.price.output");
        ObjectNode document = WorkflowBuilder.named("collection-flow")
                .body("line", line)
                .body("tax", tax)
                .forEach("notify-lines", "input.lines", "line", "bodyResult", CollectionOptions.of(17, 3))
                .map("prices", "input.lines", "tax", "bodyResult.amount", CollectionOptions.of(17, 2))
                .end("done", "steps.prices.output")
                .build();

        assertEquals(
                "[{\"body\":\"line\",\"id\":\"notify-lines\",\"items\":\"input.lines\",\"maxConcurrency\":3,\"maxItems\":17,\"next\":\"prices\",\"result\":\"bodyResult\",\"type\":\"forEach\"},{\"body\":\"tax\",\"id\":\"prices\",\"items\":\"input.lines\",\"maxConcurrency\":2,\"maxItems\":17,\"next\":\"done\",\"result\":\"bodyResult.amount\",\"type\":\"forEach\"},{\"id\":\"done\",\"outputExpr\":\"steps.prices.output\",\"type\":\"end\"}]",
                Json.canonical(document.get("nodes")));
        assertEquals(
                "{\"line\":{\"entrypoint\":\"price\",\"nodes\":[{\"activity\":\"line.price\",\"id\":\"price\",\"next\":\"return\",\"type\":\"activity\"},{\"id\":\"return\",\"result\":\"steps.price.output\",\"type\":\"return\"}]},\"tax\":{\"entrypoint\":\"price\",\"nodes\":[{\"activity\":\"tax.price\",\"id\":\"price\",\"next\":\"return\",\"type\":\"activity\"},{\"id\":\"return\",\"result\":\"steps.price.output\",\"type\":\"return\"}]}}",
                Json.canonical(document.get("bodies")));
    }

    @Test
    void namedBodiesCannotReferenceThemselves() {
        Flow recursive = Flow.body()
                .forEach("nested", "input.items", "line", "bodyResult", CollectionOptions.of(2, 1))
                .returnValue("return", "steps.nested.output");
        refused(() -> workflow("recursive-body")
                .body("line", recursive)
                .forEach("lines", "input.items", "line", "bodyResult", CollectionOptions.of(2, 1))
                .end("done")
                .build(), "body reference cycle");
    }

    @Test
    void whileAndRepeatUntilWriteBoundedPreTestAndPostTestLoopNodes() {
        Flow iteration = Flow.body().step("increment", "counter.increment").returnValue("return", "steps.increment.output");
        ObjectNode document = workflow("loop-flow")
                .body("iteration", iteration)
                .whileLoop("pre", "carry < 3", "iteration", "input.start", "bodyResult",
                        LoopOptions.of(3, Duration.ofMinutes(1)).withDelay(Duration.ofMillis(250)).withOnError("failed"))
                .repeatUntil("post", "carry >= 5", "iteration", "steps.pre.output", "bodyResult",
                        LoopOptions.of(5, Duration.ofMinutes(2)))
                .end("done")
                .end("failed")
                .build();

        assertEquals(
                "[{\"body\":\"iteration\",\"carry\":\"bodyResult\",\"condition\":\"carry < 3\",\"delayMs\":250,\"id\":\"pre\",\"initial\":\"input.start\",\"maxIterations\":3,\"next\":\"post\",\"onError\":\"failed\",\"timeoutMs\":60000,\"type\":\"while\"},{\"body\":\"iteration\",\"carry\":\"bodyResult\",\"condition\":\"carry >= 5\",\"id\":\"post\",\"initial\":\"steps.pre.output\",\"maxIterations\":5,\"next\":\"done\",\"timeoutMs\":120000,\"type\":\"repeatUntil\"},{\"id\":\"done\",\"type\":\"end\"},{\"id\":\"failed\",\"type\":\"end\"}]",
                Json.canonical(document.get("nodes")));
    }

    @Test
    void theNodeBeforeAnEndLinksToItAndTheEndNeverLinksOn() {
        JsonNode doc = workflow("ending-flow").step("a", "act.a").end("done").step("b", "act.b").build();
        assertEquals("done", doc.get("nodes").get(0).get("next").textValue());
        assertFalse(doc.get("nodes").get(1).has("next"));
        assertFalse(doc.get("nodes").get(2).has("next"));
    }

    @Test
    void triggersLabelsAndSchemasGoWhereTheDocumentKeepsThem() {
        JsonNode doc = workflow("with-meta")
                .label("team", "payments")
                .trigger(Trigger.event("order.created").source("api"))
                .trigger(Trigger.manual())
                .trigger(Trigger.cron("0 3 * * *").timezone("Europe/Lisbon"))
                .trigger(Trigger.webhook("hooks").filter("data.amount > 1"))
                .trigger(Trigger.message("kafka-main").eventType("order.*"))
                .inputSchema(Map.of("type", "object"))
                .outputSchema(Map.of("type", "object"))
                .step("a", "act.a")
                .build();
        same(json("{\"name\":\"with-meta\",\"labels\":{\"team\":\"payments\"}}"), doc.get("metadata"));
        same(json("[{\"kind\":\"event\",\"eventType\":\"order.created\",\"source\":\"api\"},{\"kind\":\"manual\"},"
                        + "{\"kind\":\"cron\",\"cron\":\"0 3 * * *\",\"timezone\":\"Europe/Lisbon\"},"
                        + "{\"kind\":\"webhook\",\"endpoint\":\"hooks\",\"filter\":\"data.amount > 1\"},"
                        + "{\"kind\":\"message\",\"connector\":\"kafka-main\",\"eventType\":\"order.*\"}]"),
                doc.get("triggers"));
        same(json("{\"type\":\"object\"}"), doc.get("inputSchema"));
        same(json("{\"type\":\"object\"}"), doc.get("outputSchema"));
        same(json("{\"kind\":\"event\",\"eventType\":\"x\"}"), Trigger.fromJson(json("{\"kind\":\"event\",\"eventType\":\"x\"}")).toJson());
    }

    private static void refused(Runnable build, String mentions) {
        SagatException error = assertThrows(SagatException.class, build::run);
        assertEquals(ErrorCode.VALIDATION_FAILED, error.code());
        assertTrue(Pattern.compile(mentions).matcher(error.getMessage()).find(), error.getMessage());
    }

    @Test
    void whatTheServerWouldRefuseAndTheBuilderCanSeeIsRefusedHere() {
        refused(() -> workflow("Bad Name"), "workflow name");
        refused(() -> workflow("ab"), "workflow name");
        refused(() -> workflow("empty-flow").build(), "at least one node");
        refused(() -> workflow("bad-id").step("item~c", "x").build(), "invalid node id");
        refused(() -> workflow("dup-ids").step("a", "x").step("a", "y").build(), "used twice");
        refused(() -> workflow("dup-nested").step("a", "x")
                .parallel("p", Flow.Join.ALL, Flow.create().step("a", "y"), Flow.create().step("b", "z")).build(), "used twice");
        refused(() -> workflow("one-branch").parallel("p", Flow.Join.ALL, Flow.create().step("a", "x")), "two branches");
        refused(() -> workflow("empty-branch").parallel("p", Flow.Join.ALL, Flow.create().step("a", "x"), Flow.create()), "empty branch");
        refused(() -> workflow("empty-saga").saga("s", SagaOptions.create(), Flow.create()), "empty body");
        refused(() -> workflow("saga-end").saga("s", SagaOptions.create(), Flow.create().step("a", "x").end("e")), "end node");
        refused(() -> workflow("both").step("a", "x", StepOptions.create().irreversible(true).compensateWith("undo")), "irreversible");
        refused(() -> workflow("bad-secret").step("a", "x", StepOptions.create().secrets(List.of("Bad Secret"))), "secret");
        refused(() -> workflow("bad-timer").sleepMs("t", 0), "duration");
        refused(() -> workflow("bad-timer-2").sleep("t", Duration.ofNanos(1500)), "whole number of milliseconds");
        refused(() -> workflow("dangling").condition("c", "true", "nowhere", "a").step("a", "x").build(), "not a node");
        refused(() -> workflow("no-switch-cases").switchCase("s", List.of(), "a"), "between 1 and 32 cases");
        refused(() -> workflow("too-many-cases").switchCase("s", java.util.stream.IntStream.range(0, 33)
                .mapToObj(i -> new SwitchCase("case-" + i, "true", "a")).toList(), "a"), "between 1 and 32 cases");
        refused(() -> workflow("duplicate-cases").switchCase("s", List.of(
                new SwitchCase("same", "true", "a"), new SwitchCase("same", "false", "b")), "a"), "case id");
        refused(() -> workflow("empty-case-id").switchCase("s", List.of(new SwitchCase("", "true", "a")), "a"), "without an id");
        refused(() -> workflow("empty-case-when").switchCase("s", List.of(new SwitchCase("one", "", "a")), "a"), "when expression");
        refused(() -> workflow("empty-case-target").switchCase("s", List.of(new SwitchCase("one", "true", "")), "a"), "needs a target");
        refused(() -> workflow("empty-switch-default").switchCase("s", List.of(new SwitchCase("one", "true", "a")), ""), "default target");
        refused(() -> workflow("dangling-switch-case").switchCase("s", List.of(
                new SwitchCase("one", "true", "nowhere")), "a").step("a", "x").build(), "not a node");
        refused(() -> workflow("dangling-switch-default").switchCase("s", List.of(
                new SwitchCase("one", "true", "a")), "nowhere").step("a", "x").build(), "not a node");
        refused(() -> workflow("dangling-timeout").waitForEvent("w", WaitForEventOptions.of("e", "x", 1).onTimeout("nowhere")).build(), "not a node");
        refused(() -> workflow("no-activity").step("a", ""), "activity name");
        refused(() -> workflow("no-id").step("", "x"), "needs an id");
        refused(() -> workflow("bad-wait").waitForEvent("w", WaitForEventOptions.of("e", "x", 0)), "timeout");
        refused(() -> workflow("bad-schema").inputSchema(List.of(1)), "JSON object");
    }

    @Test
    void theCanonicalTextSortsKeysAtEveryDepthAndLeavesOutWhitespace() {
        String text = workflow("canon-flow").step("a", "act.a", StepOptions.create().retry(RetryOptions.create().maxAttempts(2))).toJson();
        assertTrue(text.startsWith("{\"apiVersion\":"), text);
        assertFalse(text.contains(" "));
        assertEquals(
                "{\"apiVersion\":\"sagat-octopus-orchestrator.io/v1\",\"entrypoint\":\"a\",\"kind\":\"Workflow\",\"metadata\":{\"name\":\"canon-flow\"},"
                        + "\"nodes\":[{\"activity\":\"act.a\",\"id\":\"a\",\"retry\":{\"maxAttempts\":2},\"type\":\"activity\"}]}",
                text);
    }

    @Test
    void buildingTwiceGivesTheSameDocumentAndHasNoSideEffect() {
        WorkflowBuilder builder = workflow("twice-flow").step("a", "act.a").step("b", "act.b");
        assertEquals(builder.toJson(), builder.toJson());
        builder.build().put("tampered", true);
        assertFalse(builder.toJson().contains("tampered"), "the document handed out is a copy");
    }

    @Test
    void aFlowBuiltApartIsAppendedInOrder() {
        Flow tail = Flow.create().step("c", "act.c").step("d", "act.d");
        JsonNode doc = workflow("append-flow").step("a", "act.a").append(tail).build();
        assertEquals(List.of("a", "c", "d"), doc.get("nodes").findValuesAsText("id"));
        assertEquals("c", doc.get("nodes").get(0).get("next").textValue());
        assertEquals("act.c", tail.flatten().get(0).get("activity").textValue(), "the flow handed in is not changed");
    }

    @Test
    void aDuplicateNodeIdIsRaisedWhenTheNodeIsAddedNotWhenTheDocumentIsBuilt() {
        WorkflowBuilder builder = workflow("dup-at-add").step("a", "x");
        SagatException error = assertThrows(SagatException.class, () -> builder.step("a", "y"));
        assertEquals(ErrorCode.VALIDATION_FAILED, error.code());
        assertTrue(error.getMessage().contains("used twice"), error.getMessage());
        // every primitive checks it
        assertThrows(SagatException.class, () -> builder.sleepMs("a", 5));
        assertThrows(SagatException.class, () -> builder.end("a"));
        assertThrows(SagatException.class, () -> builder.condition("a", "true", "a", "a"));
        assertThrows(SagatException.class, () -> builder.waitForEvent("a", WaitForEventOptions.of("e", "x", 1)));
        assertThrows(SagatException.class, () -> builder.invokeChild("a", "child-flow"));
        Flow flow = Flow.create().step("p", "x");
        assertThrows(SagatException.class, () -> flow.step("p", "y"));
        // the failed add did not leave a node behind
        assertEquals(List.of("a"), builder.build().get("nodes").findValuesAsText("id"));
    }

    @Test
    void aNodeIdIsUniqueAcrossNestedFlowsAtTheMomentTheyAreJoined() {
        Flow branchOne = Flow.create().step("card", "pay.card");
        Flow branchTwo = Flow.create().step("a", "x");
        WorkflowBuilder builder = workflow("nested-dups").step("a", "act.a");
        // a branch that holds an id the workflow already has
        SagatException error = assertThrows(SagatException.class, () -> builder.parallel("split", Flow.Join.ALL, branchOne, branchTwo));
        assertEquals(ErrorCode.VALIDATION_FAILED, error.code());
        assertTrue(error.getMessage().contains("used twice"), error.getMessage());
        // two branches that hold the same id
        assertThrows(SagatException.class, () -> workflow("two-branches").parallel("split", Flow.Join.ALL, Flow.create().step("same", "x"), Flow.create().step("same", "y")));
        // the id of the parallel node itself against its branches
        assertThrows(SagatException.class, () -> workflow("self-clash").parallel("same", Flow.Join.ALL, Flow.create().step("same", "x"), Flow.create().step("b", "y")));
        // a saga body against the workflow
        assertThrows(SagatException.class, () -> workflow("saga-clash").step("a", "x").saga("tx", SagaOptions.create(), Flow.create().step("a", "y")));
    }

    @Test
    void aFlowIsReadWhenBuildIsCalledSoAStepAddedAfterItWasJoinedIsPartOfTheDocument() {
        Flow branch = Flow.create().step("card", "pay.card");
        WorkflowBuilder builder = workflow("late-add").step("first", "x").parallel("split", Flow.Join.ALL, branch, Flow.create().step("stock", "y"));
        branch.step("fraud", "pay.fraud"); // after the join
        JsonNode doc = builder.build();
        assertEquals(List.of("first", "split", "card", "fraud", "stock"), doc.get("nodes").findValuesAsText("id"), "four steps and the split: the late one is in");
        assertEquals("fraud", doc.get("nodes").get(2).get("next").textValue(), "and the branch is linked through it");
        assertFalse(doc.get("nodes").get(3).has("next"));
        // the same for the body of a saga
        Flow body = Flow.create().step("reserve", "a.reserve");
        WorkflowBuilder sagas = workflow("late-saga").saga("tx", SagaOptions.create(), body).step("after", "z");
        body.step("submit", "a.submit");
        assertEquals(List.of("tx", "after", "reserve", "submit"), sagas.build().get("nodes").findValuesAsText("id"));
        // and a flow that grows deeper after both joins
        Flow inner = Flow.create().step("deep", "d");
        Flow outer = Flow.create().step("outer", "o").parallel("fan", Flow.Join.ALL, inner, Flow.create().step("side", "s"));
        WorkflowBuilder nested = workflow("late-nested").parallel("top", Flow.Join.ANY, outer, Flow.create().step("other", "w"));
        inner.step("deeper", "dd");
        assertTrue(nested.build().get("nodes").findValuesAsText("id").contains("deeper"));
    }

    @Test
    void aStepAddedToAFlowAfterTheJoinIsCheckedAgainstTheWholeDocumentWhenItIsAdded() {
        Flow branch = Flow.create().step("card", "pay.card");
        Flow sibling = Flow.create().step("stock", "y");
        WorkflowBuilder builder = workflow("late-dup").step("first", "x").parallel("split", Flow.Join.ALL, branch, sibling);
        assertThrows(SagatException.class, () -> branch.step("first", "z"), "an id of the workflow");
        assertThrows(SagatException.class, () -> branch.step("stock", "z"), "an id of the sibling branch");
        assertThrows(SagatException.class, () -> branch.step("split", "z"), "the id of the parallel node");
        assertThrows(SagatException.class, () -> sibling.step("card", "z"));
        assertThrows(SagatException.class, () -> builder.step("card", "z"), "the workflow cannot take a branch's id");
        assertThrows(SagatException.class, () -> builder.step("stock", "z"));
        // nothing was left behind by the refusals
        assertEquals(List.of("first", "split", "card", "stock"), builder.build().get("nodes").findValuesAsText("id"));
        // a flow joined to two workflows is read by both
        Flow shared = Flow.create().step("shared", "s");
        WorkflowBuilder one = workflow("first-use").parallel("fan", Flow.Join.ALL, shared, Flow.create().step("a1", "x"));
        WorkflowBuilder two = workflow("second-use").parallel("fan", Flow.Join.ALL, shared, Flow.create().step("a2", "x"));
        shared.step("grown", "g");
        assertTrue(one.build().get("nodes").findValuesAsText("id").contains("grown"));
        assertTrue(two.build().get("nodes").findValuesAsText("id").contains("grown"));
        // the id of a step added to the shared flow is checked against both documents
        assertThrows(SagatException.class, () -> shared.step("a1", "z"));
        assertThrows(SagatException.class, () -> shared.step("a2", "z"));
    }

    @Test
    void buildChecksTheIdsOfTheWholeDocumentAgainAsASafetyNet() throws Exception {
        Flow branch = Flow.create().step("card", "pay.card");
        WorkflowBuilder builder = workflow("safety-net").step("first", "x").parallel("split", Flow.Join.ALL, branch, Flow.create().step("stock", "y"));
        // a node that got in without the add-time check (here by reflection, as a bug in the SDK would let it)
        java.lang.reflect.Field nodes = Flow.class.getDeclaredField("nodes");
        nodes.setAccessible(true);
        @SuppressWarnings("unchecked")
        List<com.fasterxml.jackson.databind.node.ObjectNode> inside = (List<com.fasterxml.jackson.databind.node.ObjectNode>) nodes.get(branch);
        inside.add((com.fasterxml.jackson.databind.node.ObjectNode) json("{\"id\":\"first\",\"type\":\"activity\",\"activity\":\"x\"}"));
        SagatException error = assertThrows(SagatException.class, builder::build);
        assertEquals(ErrorCode.VALIDATION_FAILED, error.code());
        assertTrue(error.getMessage().contains("used twice"), error.getMessage());
    }

    @Test
    void aFlowAppendedToAWorkflowIsCheckedWhenItIsAppended() {
        WorkflowBuilder builder = workflow("appended").step("a", "x");
        assertThrows(SagatException.class, () -> builder.append(Flow.create().step("b", "y").step("a", "z")));
        // a flow can be appended to several workflows: each takes a copy
        Flow shared = Flow.create().step("s", "x");
        workflow("one").append(shared);
        WorkflowBuilder other = workflow("two").step("t", "x");
        other.append(shared);
        assertEquals(List.of("t", "s"), other.build().get("nodes").findValuesAsText("id"));
    }

    @Test
    void theCanonicalTextRefusesAWholeNumberBeyondTwoToThe53MinusOneByValueAndTheDocumentStillBuilds() {
        for (Object maximum : new Object[] {9007199254740993L, new java.math.BigDecimal("1E+20"), new java.math.BigDecimal("9007199254740992.0"), 2.5e19, 1e20}) {
            WorkflowBuilder builder = workflow("unsafe-number").step("a", "x.y").inputSchema(Map.of("type", "object", "maximum", maximum));
            assertEquals("object", builder.build().get("inputSchema").get("type").textValue(), "build() returns the document");
            SagatException error = assertThrows(SagatException.class, builder::toJson, String.valueOf(maximum));
            assertEquals(ErrorCode.VALIDATION_FAILED, error.code(), String.valueOf(maximum));
            assertTrue(error.getMessage().contains("$.inputSchema.maximum"), error.getMessage());
        }
        for (Object maximum : new Object[] {new java.math.BigDecimal("1E+21"), 1e21, 4.35, 0.000001, new java.math.BigDecimal("12345.678")}) {
            String text = workflow("safe-number").step("a", "x.y").inputSchema(Map.of("maximum", maximum)).toJson();
            assertTrue(text.contains("\"maximum\":"), text);
        }
    }
}
