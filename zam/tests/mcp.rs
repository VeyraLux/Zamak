//! `zam mcp`：按 MCP 协议（每行一条 JSON-RPC 消息）与真正的 `zam mcp` 进程对话，
//! 覆盖初始化、工具列表、检查、运行（带参数与标准输入）、测试、格式化与查文档，路径和代码两种给法。

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let message =
            json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params });
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], self.next, "{reply}");
        reply["result"].clone()
    }

    fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let result = self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        (
            result["content"][0]["text"].as_str().unwrap().to_owned(),
            result["isError"].as_bool().unwrap(),
        )
    }
}

#[test]
fn mcp_server_exposes_the_zamak_tools() {
    let root = std::env::temp_dir().join(format!("zam-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("bad.zm"),
        "fn main():\n    let s = [1]\n    let t = s\n    println(s)\n",
    )
    .unwrap();
    std::fs::write(
        root.join("echo.zm"),
        "use std/env\nuse std/io\n\nfn main() -> !string:\n    let word = env.arg(0)?\n    let mut line = \"\"\n    let got = io.read_line(&mut line)?\n    println(f\"{word} {line} {got}\")\n",
    )
    .unwrap();
    std::fs::write(
        root.join("unit.zm"),
        "fn add(a: i64, b: i64) -> i64:\n    a + b\n\nfn test_add():\n    assert add(2, 2) == 5\n",
    )
    .unwrap();
    std::fs::write(root.join("messy.zm"), "fn main():\n  println(\"hi\")   \n").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("mcp")
        .current_dir(&root)
        .env("ZAMAK_CACHE_DIR", root.join("cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .env("ZAMAK_LANG", "en")
        .spawn()
        .unwrap();
    let mut client = Client {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        next: 0,
    };

    let init = client.request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }));
    assert_eq!(init["protocolVersion"], "2025-06-18");
    assert_eq!(init["serverInfo"]["name"], "zamak");
    // 语言参考与错误码表作为资源提供：客户端可以挂在上下文里，不用每次调工具。
    assert!(init["capabilities"]["resources"].is_object(), "{init}");
    let resources = client.request("resources/list", json!({}));
    let uris: Vec<&str> = resources["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|resource| resource["uri"].as_str().unwrap())
        .collect();
    assert_eq!(uris, vec!["zamak://reference", "zamak://diagnostics"]);
    writeln!(
        client.input,
        "{}",
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    )
    .unwrap();
    let tools = client.request("tools/list", json!({}));
    let names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["docs", "check", "run", "test", "format", "build", "hover"]
    );

    // check：与 `zam check --json` 相同的诊断。
    let (report, error) = client.tool("check", json!({ "path": "bad.zm" }));
    assert!(!error);
    let report: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["ok"], false);
    assert_eq!(report["diagnostics"][0]["code"], "ZM301");

    // run：程序参数与标准输入都传得进去。
    let (output, error) = client.tool(
        "run",
        json!({ "path": "echo.zm", "args": ["hello"], "stdin": "world\n" }),
    );
    assert!(!error, "{output}");
    assert!(
        output.starts_with("exit code: 0\n--- stdout\nhello world True\n"),
        "{output}"
    );

    // test：失败的断言让结果带 isError，报告里有两边的值。
    let (report, error) = client.tool("test", json!({ "path": "unit.zm" }));
    assert!(error);
    assert!(report.contains("test_add ... FAILED"), "{report}");

    // format：改写文件并列出改了哪些。
    let (formatted, _) = client.tool("format", json!({ "path": "messy.zm" }));
    assert!(formatted.starts_with("formatted:"), "{formatted}");
    assert_eq!(
        std::fs::read_to_string(root.join("messy.zm"))
            .unwrap()
            .replace("\r\n", "\n"),
        "fn main():\n    println(\"hi\")\n"
    );

    // docs：不带问题是核心页，带问题只给答得上的那一段。
    let (core, _) = client.tool("docs", json!({}));
    assert!(core.starts_with("# Zamak\n"), "{core}");
    let (meaning, _) = client.tool("docs", json!({ "query": "ZM301" }));
    assert!(meaning.starts_with("ZM301 (ownership)"), "{meaning}");
    let (nothing, error) = client.tool("docs", json!({ "query": "quux" }));
    assert!(error && nothing.contains("topics: "), "{nothing}");

    // 直接给代码：诊断里的文件叫 main.zm，不露出临时路径。
    let broken = "fn main():\n    let x: i64 = \"a\"\n";
    let (report, _) = client.tool("check", json!({ "code": broken }));
    let report: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["diagnostics"][0]["file"], "main.zm", "{report}");
    let (problem, error) = client.tool("run", json!({ "code": broken }));
    assert!(error && problem.starts_with("error[ZM200]"), "{problem}");
    assert!(problem.contains("--> main.zm:2:"), "{problem}");
    // 程序在服务器所在的文件夹里运行，项目里的文件读得到。
    let (output, error) = client.tool(
        "run",
        json!({ "code": "fn main() -> !string:\n    print(len(fs.read(\"unit.zm\")?.splitlines()), env.args())\n", "args": ["a b"] }),
    );
    assert!(!error, "{output}");
    assert_eq!(output, "exit code: 0\n--- stdout\n5 ['a b']\n");
    let (output, error) = client.tool(
        "run",
        json!({ "code": "fn main():\n    print(1)\n    print([1][3])\n" }),
    );
    assert!(error && output.starts_with("exit code: 1\n--- stdout\n1\n--- stderr\nzam: "));
    let (report, error) = client.tool(
        "test",
        json!({ "code": "fn test_a():\n    assert 1 == 1\nfn test_b():\n    assert 1 == 2\n", "filter": "test_a" }),
    );
    assert!(!error && report.contains("test_a ... ok"), "{report}");
    assert!(!report.contains("test_b"), "{report}");
    let (formatted, _) = client.tool("format", json!({ "code": "fn main():\n  print(1)  \n" }));
    assert_eq!(formatted, "fn main():\n    print(1)\n");
    // build：给出能直接运行的文件。
    let (executable, error) = client.tool("build", json!({ "path": "messy.zm" }));
    assert!(!error, "{executable}");
    let ran = Command::new(root.join(&executable)).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), "hi");

    // hover：按行、列（从 1 起）给出那里的类型或签名。
    let (label, error) = client.tool(
        "hover",
        json!({ "path": "bad.zm", "line": 2, "column": 10 }),
    );
    assert!(!error, "{label}");
    assert_eq!(label, "s: [i64]", "{label}");
    let (signature, error) =
        client.tool("hover", json!({ "path": "bad.zm", "line": 4, "column": 6 }));
    assert!(!error, "{signature}");
    assert!(signature.contains("fn println"), "{signature}");

    drop(client);
    assert!(child.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&root);
}
