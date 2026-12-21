import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";

test("independent MCP sessions can inspect earlier checkpoints without restoring files", async t => {
    const dir = mkdtempSync(join(tmpdir(), "ctx-session-"));
    t.after(() => rmSync(dir, {recursive: true, force: true}));
    const project = join(dir, "project");
    mkdirSync(project);
    const env = {...process.env, CTX_BIN: resolve("../target/debug/ctx"),
        CTX_AGENT_DATA_DIR: join(dir, "store"), CTX_AGENT_NO_WATCH: "1"};
    const cli = (...args) => execFileSync(env.CTX_BIN, ["-p", project, ...args], {env, encoding:"utf8"});
    const git = (...args) => execFileSync("git", args, {cwd:project});
    const write = (name, value) => writeFileSync(join(project, name), value);
    git("init", "-q");
    write(".gitignore", ".env\n");
    write(".env", "ignored");
    write("app.py", "a = 1");
    cli("init");
    async function call(name, args) {
        const client = new Client({name:"session-test", version:"1"});
        try {
            await client.connect(new StdioClientTransport({command:process.execPath, args:["dist/index.js"], env}));
            const result = await client.callTool({name, arguments:{project_path:project,...args}});
            assert.ok(!result.isError, result.content[0].text);
            return JSON.parse(result.content[0].text);
        } finally {
            await client.close();
        }
    }
    const saved = await call("ctx_handoff", {task:"--ilk görev", next:"test", tried:["--dry-run"]});
    assert.equal(saved.dirty_count, 2);
    assert.deepEqual(JSON.parse(cli("resume","--json")).pending_changes, []);
    write("app.py", "a = 2");
    cli("handoff", "second", "--next", "build");
    const {history} = await call("ctx_resume", {list:true});
    assert.deepEqual(history.map(x => x.task), ["second", "--ilk görev"]);
    const state = await call("ctx_resume", {id:saved.id});
    assert.deepEqual(state.pending_changes, ["app.py"]);
    assert.deepEqual(state.tried, ["--dry-run"]);
    assert.ok(!JSON.stringify(state).includes("a = 2"));
    git("add", ".");
    git("-c","user.name=Test","-c","user.email=test@example.invalid","commit","-qm","init");
    const committed = JSON.parse(cli("resume", "--json"));
    assert.equal(committed.head_changed, true);
    assert.deepEqual(committed.pending_now, []);
    for (let n=0; n<20; n++) cli("handoff", String(n), "--next", "step");
    const recent = JSON.parse(cli("resume","--list","--json")).history;
    assert.equal(recent.length,20);
    assert.equal(recent[0].task,"19");
    assert.equal(recent.at(-1).task,"0");
});
