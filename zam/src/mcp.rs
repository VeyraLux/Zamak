//! `zam mcp`：给 AI 编程助手用的 MCP（Model Context Protocol）服务器，经 stdin/stdout 通信，
//! 每行一条 JSON-RPC 消息。
//!
//! 助手的上下文很贵，所以每样东西都只给用得上的：工具说明只有几句，手册按问题取（见 docs.rs），
//! 诊断和程序输出太长时留头留尾。
//!
//! 工具：
//! - `docs`：手册的核心页，或者答得上问题的那一小段（主题、函数名、错误码、几个词）。
//! - `check`、`run`、`test`、`format`、`build`：调用 zam 自己的子命令，结果与命令行一致
//!   （check 返回 `--json` 的诊断）。另起进程运行，编译器内部出意外也不会拖垮服务器。
//!   前四个也能直接收一段代码（`code`），试个小例子不用先写文件。
//! - `hover`：某个位置上的名字是什么类型、什么签名。
//!
//! 资源（`resources/list`、`resources/read`）：核心页（`zamak://reference`）、错误码表
//! （`zamak://diagnostics`）和每个主题（`zamak://docs/lists`）。

use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 最新的协议版本；客户端要求别的版本时照它说的回（我们只用到各版本共有的部分）。
const PROTOCOL: &str = "2025-06-18";
/// 程序输出最多给这么多字节：开头和结尾各留一段，中间省掉的写明多少。
const LIMIT: usize = 16 * 1024;
/// 一次最多给几条诊断。先改前面的，后面的多半是连带的。
const DIAGNOSTICS_SHOWN: usize = 20;
/// 程序最多跑多久；编译不算在内。
const RUN_SECONDS: u64 = 60;
/// MCP 资源的 URI：核心页、错误码表、各个主题。
const REFERENCE_URI: &str = "zamak://reference";
const DIAGNOSTICS_URI: &str = "zamak://diagnostics";
const TOPIC_URI: &str = "zamak://docs/";

pub fn run() -> crate::project::Result<()> {
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            send(
                &json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } }),
            );
            continue;
        };
        if let Some(reply) = handle(&message) {
            send(&reply);
        }
    }
    Ok(())
}

fn send(message: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{message}");
    let _ = out.flush();
}

/// 处理一条消息；通知（没有 id）不回复。
fn handle(message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let params = &message["params"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL),
            "capabilities": { "tools": {}, "resources": {} },
            "serverInfo": { "name": "zamak", "title": "Zamak", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Zamak reads like Python, has static types, and compiles to native programs. Before you write Zamak, call docs without a query once: it returns the one-page core. After that, look up only what you need, and call check after every change. Paths are relative to the folder the server runs in.",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => Ok(call(
            params["name"].as_str().unwrap_or_default(),
            &params["arguments"],
        )),
        "resources/list" => Ok(json!({ "resources": resources() })),
        "resources/templates/list" => Ok(json!({ "resourceTemplates": [{
            "uriTemplate": format!("{TOPIC_URI}{{topic}}"),
            "name": "Zamak topic",
            "description": "One topic of the Zamak reference, such as lists, errors, or http. The core page lists the topics.",
            "mimeType": "text/markdown",
        }] })),
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or_default();
            match resource(uri) {
                Some(text) => Ok(json!({
                    "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }],
                })),
                None => {
                    Err(json!({ "code": -32602, "message": format!("unknown resource {uri}") }))
                }
            }
        }
        method => Err(json!({ "code": -32601, "message": format!("unknown method {method}") })),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    })
}

fn tools() -> Value {
    let path = json!({ "type": "string", "description": "A .zm file or project folder; by default \".\"." });
    let code = json!({ "type": "string", "description": "Zamak source instead of a path." });
    let read_only = json!({ "readOnlyHint": true });
    json!([
        {
            "name": "docs",
            "title": "Look up Zamak",
            "description": "Without a query, return the one-page core of the language: read it once before you write Zamak. With a query, return only the part that answers it: a topic (lists), a name (json.loads), an error code (ZM301), or a few words (read a file).",
            "inputSchema": { "type": "object", "properties": { "query": { "type": "string" } } },
            "annotations": read_only,
        },
        {
            "name": "check",
            "title": "Check Zamak code",
            "description": "Check types and ownership without compiling. Call it after every change. Returns ok and the diagnostics, each with file, line, column, code, message, and suggestion.",
            "inputSchema": { "type": "object", "properties": { "path": path, "code": code } },
            "annotations": read_only,
        },
        {
            "name": "run",
            "title": "Run a Zamak program",
            "description": format!("Build and run a program. Returns the exit code, standard output, and standard error. Stops the program after {RUN_SECONDS} seconds."),
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "code": code,
                "args": { "type": "array", "items": { "type": "string" }, "description": "Arguments for the program." },
                "stdin": { "type": "string", "description": "Text for its standard input." },
            } },
        },
        {
            "name": "test",
            "title": "Run Zamak tests",
            "description": "Run the functions named test_... and return the report. Failures show the assertion and its values.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "code": code,
                "filter": { "type": "string", "description": "Run only the tests whose names contain this." },
            } },
        },
        {
            "name": "format",
            "title": "Format Zamak code",
            "description": "Format as zam fmt does. With path, rewrite the files and list the changed ones. With code, return the formatted code.",
            "inputSchema": { "type": "object", "properties": { "path": path, "code": code } },
            "annotations": { "idempotentHint": true },
        },
        {
            "name": "build",
            "title": "Build a Zamak program",
            "description": "Compile to a standalone executable and return its path.",
            "inputSchema": { "type": "object", "properties": { "path": path } },
        },
        {
            "name": "hover",
            "title": "Look up a type at a position",
            "description": "Return the inferred type, or the signature, of the name at a line and column, both counted from 1.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "line": { "type": "integer" },
                "column": { "type": "integer" },
            }, "required": ["line", "column"] },
            "annotations": read_only,
        },
    ])
}

/// 参数对不对得上工具的声明。写错的名字要指出来：悄悄忽略的话，`check(file="a.zm")` 会去检查
/// 整个项目，助手还以为检查的是那个文件。
fn wrong_arguments(name: &str, arguments: &Value) -> Option<String> {
    let tools = tools();
    let known = tools.as_array().into_iter().flatten();
    let Some(tool) = known.clone().find(|tool| tool["name"] == name) else {
        let names: Vec<&str> = known.filter_map(|tool| tool["name"].as_str()).collect();
        return Some(format!(
            "unknown tool {name}; the tools are {}",
            names.join(", ")
        ));
    };
    let schema = &tool["inputSchema"];
    let properties = schema["properties"].as_object()?;
    if !arguments.is_object() && !arguments.is_null() {
        return Some(format!("{name}: the arguments must be an object"));
    }
    for (key, value) in arguments.as_object().into_iter().flatten() {
        let Some(property) = properties.get(key) else {
            let names: Vec<&str> = properties.keys().map(String::as_str).collect();
            return Some(format!(
                "{name} has no argument {key}; it takes {}",
                names.join(", ")
            ));
        };
        let (fits, kind) = match property["type"].as_str() {
            Some("integer") => (value.is_u64(), "a whole number"),
            Some("array") => (
                value
                    .as_array()
                    .is_some_and(|items| items.iter().all(Value::is_string)),
                "a list of strings",
            ),
            _ => (value.is_string(), "a string"),
        };
        if !fits && !value.is_null() {
            return Some(format!("{name}: {key} must be {kind}"));
        }
    }
    for key in schema["required"].as_array().into_iter().flatten() {
        let key = key.as_str().unwrap_or_default();
        if arguments[key].is_null() {
            return Some(format!("{name} needs {key}"));
        }
    }
    if !arguments["path"].is_null() && !arguments["code"].is_null() {
        return Some(format!("{name}: pass path or code, not both"));
    }
    None
}

/// `resources/list`：可以挂在上下文里的文档。
fn resources() -> Value {
    json!([
        {
            "uri": REFERENCE_URI,
            "name": "Zamak core",
            "title": "Zamak core",
            "description": "One page to read before you write Zamak: the syntax, how it differs from Python, and the list of topics.",
            "mimeType": "text/markdown",
        },
        {
            "uri": DIAGNOSTICS_URI,
            "name": "Zamak diagnostic codes",
            "title": "Zamak diagnostic codes",
            "description": "Every diagnostic code with its category and meaning.",
            "mimeType": "text/markdown",
        },
    ])
}

/// `resources/read`：按 URI 取出文档原文；没有这个 URI 时返回 None。
fn resource(uri: &str) -> Option<String> {
    match uri {
        REFERENCE_URI => Some(crate::docs::core().to_owned()),
        DIAGNOSTICS_URI => Some(crate::docs::diagnostics().to_owned()),
        _ => crate::docs::lookup(uri.strip_prefix(TOPIC_URI)?).ok(),
    }
}

/// 要检查、运行的东西：用户给的路径，或者写进临时文件夹的一段代码。
struct Source {
    path: String,
    folder: Option<PathBuf>,
}

impl Source {
    fn new(arguments: &Value) -> std::io::Result<Source> {
        let Some(code) = arguments["code"].as_str() else {
            let path = arguments["path"].as_str().filter(|path| !path.is_empty());
            return Ok(Source {
                path: path.unwrap_or(".").to_owned(),
                folder: None,
            });
        };
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("zam-mcp-code-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder)?;
        let file = folder.join("main.zm");
        std::fs::write(&file, code)?;
        Ok(Source {
            path: file.to_string_lossy().into_owned(),
            folder: Some(folder),
        })
    }

    /// 诊断里的临时路径对助手没有意义，写成 `main.zm`；JSON 里的反斜杠是转义过的。
    fn shown(&self, text: &str) -> String {
        if self.folder.is_none() {
            return text.to_owned();
        }
        let escaped = self.path.replace('\\', "\\\\");
        text.replace(&escaped, "main.zm")
            .replace(&self.path, "main.zm")
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

fn text(content: String, error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": content }], "isError": error })
}

fn call(name: &str, arguments: &Value) -> Value {
    if let Some(problem) = wrong_arguments(name, arguments) {
        return text(problem, true);
    }
    let source = match Source::new(arguments) {
        Ok(source) => source,
        Err(error) => return text(format!("cannot write the code to a file: {error}"), true),
    };
    let path = source.path.as_str();
    match name {
        "docs" => match crate::docs::lookup(arguments["query"].as_str().unwrap_or_default()) {
            Ok(answer) => text(answer, false),
            Err(problem) => text(problem, true),
        },
        "check" => {
            let output = zam(&["check", "--json", path], None, Duration::from_secs(300));
            let report = output.stdout.lines().find(|line| line.starts_with('{'));
            match report {
                Some(report) => text(shorten(&source.shown(report)), false),
                None => text(clip(&source.shown(&output.stderr)), true),
            }
        }
        "build" => match build(&source) {
            Ok(executable) => text(executable, false),
            Err(problem) => text(problem, true),
        },
        "run" => {
            // 先编译再运行，两步分开：编译慢不占程序的时间，到点结束的也是程序自己。
            let executable = match build(&source) {
                Ok(executable) => executable,
                Err(problem) => return text(problem, true),
            };
            let items = arguments["args"].as_array().into_iter().flatten();
            let args: Vec<&str> = items.filter_map(Value::as_str).collect();
            let mut program = Command::new(executable);
            program.args(args);
            let stdin = arguments["stdin"].as_str();
            let output = execute(program, stdin, Duration::from_secs(RUN_SECONDS));
            let mut answer = format!("exit code: {}\n--- stdout\n", output.status);
            answer.push_str(&clip(&output.stdout));
            if !output.stderr.is_empty() {
                if !answer.ends_with('\n') {
                    answer.push('\n');
                }
                answer.push_str(&format!("--- stderr\n{}", clip(&output.stderr)));
            }
            text(answer, output.status != "0")
        }
        "test" => {
            let mut args = vec!["test", path];
            if let Some(filter) = arguments["filter"].as_str().filter(|f| !f.is_empty()) {
                args.push(filter);
            }
            let output = zam(&args, None, Duration::from_secs(600));
            let failed = output.status != "0";
            let mut answer = output.stdout;
            if failed && answer.trim().is_empty() {
                answer = without_progress(&output.stderr);
            }
            let answer = clip(&source.shown(&answer));
            text(format!("exit code: {}\n{answer}", output.status), failed)
        }
        "format" => {
            let output = zam(&["fmt", path], None, Duration::from_secs(120));
            if output.status != "0" {
                return text(clip(&source.shown(&output.stderr)), true);
            }
            if source.folder.is_some() {
                return match std::fs::read_to_string(path) {
                    Ok(formatted) => text(formatted.replace("\r\n", "\n"), false),
                    Err(error) => text(format!("cannot read the formatted code: {error}"), true),
                };
            }
            let changed: Vec<&str> = output
                .stderr
                .lines()
                .filter_map(|line| line.strip_prefix("FORMAT "))
                .collect();
            text(
                if changed.is_empty() {
                    "already formatted".to_owned()
                } else {
                    format!("formatted:\n{}", changed.join("\n"))
                },
                false,
            )
        }
        _ => hover(
            path,
            arguments["line"].as_u64(),
            arguments["column"].as_u64(),
        ),
    }
}

/// 编译，给出可执行文件的路径；编译不过时是诊断。
fn build(source: &Source) -> Result<String, String> {
    let output = zam(&["build", &source.path], None, Duration::from_secs(300));
    let executable = output
        .stderr
        .lines()
        .find_map(|line| line.strip_prefix("OUTPUT "));
    match executable {
        Some(executable) if output.status == "0" => Ok(executable.to_owned()),
        _ => Err(clip(&source.shown(&without_progress(&output.stderr)))),
    }
}

/// 构建进度（CACHE、OBJECT、LINK 这些行）对助手没用。
fn without_progress(stderr: &str) -> String {
    const PROGRESS: &[&str] = &["CACHE ", "OBJECT ", "LINK ", "OUTPUT ", "TIMING "];
    let kept = stderr
        .lines()
        .filter(|line| !PROGRESS.iter().any(|word| line.starts_with(word)));
    kept.map(|line| format!("{line}\n")).collect()
}

/// 诊断太多时只给前面的，写明省了几条。
fn shorten(report: &str) -> String {
    let Ok(mut parsed) = serde_json::from_str::<Value>(report) else {
        return report.to_owned();
    };
    let Some(all) = parsed["diagnostics"].as_array_mut() else {
        return report.to_owned();
    };
    if all.len() <= DIAGNOSTICS_SHOWN {
        return report.to_owned();
    }
    let omitted = all.len() - DIAGNOSTICS_SHOWN;
    all.truncate(DIAGNOSTICS_SHOWN);
    parsed["omitted"] = json!(omitted);
    parsed.to_string()
}

/// 太长的输出留头留尾：开头看得出在做什么，出错信息多半在结尾。
fn clip(output: &str) -> String {
    if output.len() <= LIMIT {
        return output.to_owned();
    }
    let (mut head, mut tail) = (LIMIT * 3 / 4, output.len() - LIMIT / 4);
    while !output.is_char_boundary(head) {
        head -= 1;
    }
    while !output.is_char_boundary(tail) {
        tail += 1;
    }
    format!(
        "{}\n... ({} bytes left out) ...\n{}",
        &output[..head],
        tail - head,
        &output[tail..]
    )
}

struct Output {
    status: String,
    stdout: String,
    stderr: String,
}

/// 运行 zam 自己的一个子命令。
fn zam(args: &[&str], stdin: Option<&str>, limit: Duration) -> Output {
    let mut command = Command::new(std::env::current_exe().unwrap_or_else(|_| "zam".into()));
    // 诊断文字给助手看，统一用英文（与 --json 一致）。
    command.args(args).env("ZAMAK_LANG", "en");
    execute(command, stdin, limit)
}

/// 运行一个程序，收下它的输出；超时就结束它。
fn execute(mut command: Command, stdin: Option<&str>, limit: Duration) -> Output {
    let child = command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            return Output {
                status: "error".into(),
                stdout: String::new(),
                stderr: format!("cannot start the program: {error}"),
            }
        }
    };
    if let (Some(text), Some(mut input)) = (stdin, child.stdin.take()) {
        let text = text.to_owned();
        std::thread::spawn(move || {
            let _ = input.write_all(text.as_bytes());
        });
    }
    // 另开线程读输出，避免管道写满后双方互等。
    let mut out = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        text
    });
    let error_reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = err.read_to_end(&mut text);
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                break status
                    .code()
                    .map_or("killed".to_owned(), |code| code.to_string())
            }
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                break format!("stopped after {} seconds", limit.as_secs());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(error) => break format!("error: {error}"),
        }
    };
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    Output {
        status,
        stdout: text(reader.join().unwrap_or_default()),
        stderr: text(error_reader.join().unwrap_or_default()),
    }
}

/// `hover`：给出文件、行、列（都从 1 起），返回那里的名字是什么——检查器推断出的局部变量
/// 类型，或函数、方法、字段、标准库函数的签名。与编辑器里的悬停用的是同一套查询。
fn hover(path: &str, line: Option<u64>, column: Option<u64>) -> Value {
    let (Some(line), Some(column)) = (line, column) else {
        return text(
            "hover needs line and column, both counted from 1".into(),
            true,
        );
    };
    // 单个文件直接读；给的是目录时找入口模块。
    let file = if path.ends_with(".zm") {
        std::path::PathBuf::from(path)
    } else {
        let root = std::path::Path::new(path);
        let manifest = root.join("zam.toml");
        let entry = std::fs::read_to_string(&manifest)
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.trim().strip_prefix("entry").map(str::to_owned))
                    .and_then(|rest| {
                        let rest = rest.trim().strip_prefix('=')?.trim();
                        Some(rest.trim_matches('"').to_owned())
                    })
            })
            .unwrap_or_else(|| "src/main.zm".to_owned());
        root.join(entry)
    };
    let text_of = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) => {
            return text(format!("cannot read {}: {error}", file.display()), true);
        }
    };
    let (line, column) = (line as usize, column as usize);
    if line == 0 || column == 0 {
        return text("line and column start at 1".into(), true);
    }
    // 编辑器里的悬停优先给出检查器的结论。
    if let Some((name, ty)) = crate::lsp::type_of(&text_of, line - 1, column - 1) {
        return text(format!("{name}: {ty}"), false);
    }
    // 不是局部变量：按声明找函数、方法、字段或标准库函数。
    match crate::lsp::describe_at(&text_of, line - 1, column - 1) {
        Some(answer) => text(answer, false),
        None => text(
            format!(
                "nothing declared at {}:{line}:{column}; put the column inside a name",
                file.display()
            ),
            true,
        ),
    }
}

/// `zam new --template ai` 写进项目的 MCP 配置（Claude Code、Cursor 等读 `.mcp.json`）。
pub fn project_config() -> String {
    "{\n  \"mcpServers\": {\n    \"zamak\": {\n      \"command\": \"zam\",\n      \"args\": [\"mcp\"]\n    }\n  }\n}\n".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_serve_the_reference_and_the_code_table() {
        let listed =
            handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/list" })).unwrap();
        let uris: Vec<&str> = listed["result"]["resources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|resource| resource["uri"].as_str().unwrap())
            .collect();
        assert_eq!(uris, vec![REFERENCE_URI, DIAGNOSTICS_URI]);

        let reference = handle(
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/read", "params": { "uri": REFERENCE_URI } }),
        )
        .unwrap();
        let served = reference["result"]["contents"][0]["text"].as_str().unwrap();
        assert_eq!(served, crate::docs::core(), "the core is served verbatim");
        assert_eq!(
            reference["result"]["contents"][0]["mimeType"],
            "text/markdown"
        );

        let codes = handle(
            &json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/read", "params": { "uri": DIAGNOSTICS_URI } }),
        )
        .unwrap();
        let table = codes["result"]["contents"][0]["text"].as_str().unwrap();
        for code in ["ZM110", "ZM201", "ZM301", "ZM421", "ZM500", "ZM900"] {
            assert!(table.contains(&format!("| `{code}` |")), "{code} missing");
        }

        // 每个主题都是一份资源。
        let topic = handle(
            &json!({ "jsonrpc": "2.0", "id": 6, "method": "resources/read", "params": { "uri": "zamak://docs/lists" } }),
        )
        .unwrap();
        let lists = topic["result"]["contents"][0]["text"].as_str().unwrap();
        assert!(lists.starts_with("# lists\n"), "{lists}");

        // 没有的 URI 是错误，不是空内容。
        let unknown = handle(
            &json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": { "uri": "zamak://nope" } }),
        )
        .unwrap();
        assert_eq!(unknown["error"]["code"], -32602);
        assert!(unknown.get("result").is_none());

        // initialize 要声明支持 resources，客户端才会去列。
        let init =
            handle(&json!({ "jsonrpc": "2.0", "id": 5, "method": "initialize", "params": {} }))
                .unwrap();
        assert!(
            init["result"]["capabilities"]["resources"].is_object(),
            "{init}"
        );
    }

    /// 写错的参数要指出来；悄悄忽略的话，检查的就不是助手以为的那个文件。
    #[test]
    fn wrong_arguments_are_named() {
        for (tool, arguments, message) in [
            (
                "check",
                json!({ "file": "a.zm" }),
                "check has no argument file; it takes",
            ),
            (
                "run",
                json!({ "args": "a b" }),
                "run: args must be a list of strings",
            ),
            (
                "run",
                json!({ "args": [1] }),
                "run: args must be a list of strings",
            ),
            (
                "hover",
                json!({ "path": "a.zm", "line": 1 }),
                "hover needs column",
            ),
            (
                "hover",
                json!({ "line": "1", "column": 2 }),
                "hover: line must be a whole number",
            ),
            (
                "test",
                json!({ "path": ".", "code": "" }),
                "test: pass path or code, not both",
            ),
            (
                "explain",
                json!({}),
                "unknown tool explain; the tools are docs, check",
            ),
        ] {
            let answer = call(tool, &arguments);
            assert_eq!(answer["isError"], true, "{tool} {arguments}");
            let said = answer["content"][0]["text"].as_str().unwrap();
            assert!(said.starts_with(message), "{said}");
        }
        // 有的客户端把没填的参数传成 null。
        assert_eq!(wrong_arguments("check", &json!({ "path": null })), None);
        assert_eq!(wrong_arguments("docs", &Value::Null), None);
    }

    /// 助手每次对话都要付工具说明的钱，所以有上限；太长的输出留头留尾，太多的诊断写明省了几条。
    #[test]
    fn what_the_assistant_reads_stays_small() {
        let listed = tools().to_string();
        assert!(listed.len() <= 3000, "tools/list is {} bytes", listed.len());

        let output = format!("first\n{}last\n", "你好\n".repeat(9000));
        let clipped = clip(&output);
        assert!(clipped.len() < LIMIT + 100);
        assert!(clipped.starts_with("first\n") && clipped.ends_with("last\n"));
        assert!(clipped.contains(" bytes left out) ..."));

        let many: Vec<Value> = (0..50).map(|line| json!({ "line": line })).collect();
        let report = json!({ "ok": false, "diagnostics": many }).to_string();
        let short: Value = serde_json::from_str(&shorten(&report)).unwrap();
        assert_eq!(short["omitted"], 30);
        assert_eq!(short["diagnostics"].as_array().unwrap().len(), 20);
    }

    #[test]
    fn notifications_get_no_reply_and_unknown_methods_an_error() {
        assert!(
            handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none()
        );
        let reply = handle(&json!({ "jsonrpc": "2.0", "id": 7, "method": "nope" })).unwrap();
        assert_eq!(reply["error"]["code"], -32601);
        let tools = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).unwrap();
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            vec!["docs", "check", "run", "test", "format", "build", "hover"]
        );
    }

    /// `hover` 工具：给文件、行、列，返回那里的类型或签名。行、列都从 1 起。
    #[test]
    fn hover_reports_types_and_signatures() {
        let root = std::env::temp_dir().join(format!("zam-mcp-hover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let source = "\
struct Circle:
    radius: f64

fn make() -> Circle:
    Circle(radius: 1.0)

fn main():
    let thing = make()
    println(thing.radius)
";
        let file = root.join("main.zm");
        std::fs::write(&file, source).unwrap();
        let path = file.to_str().unwrap();

        let body = |answer: Value| answer["content"][0]["text"].as_str().unwrap().to_owned();
        // 第 8 行 `    let thing = make()`：`thing` 的类型是检查器推断出的 `Circle`。
        let local = hover(path, Some(8), Some(10));
        assert_eq!(body(local.clone()), "thing: Circle", "{local}");
        // 第 9 行 `    println(thing.radius)`：`thing` 在第 13–17 列，仍是 `Circle`。
        assert_eq!(body(hover(path, Some(9), Some(14))), "thing: Circle");
        // `make` 是函数，给出签名。
        let function = body(hover(path, Some(8), Some(18)));
        assert!(function.contains("fn make() -> Circle"), "{function}");
        // 结构体声明处给出它的定义。
        let declared = body(hover(path, Some(1), Some(9)));
        assert!(declared.contains("struct Circle"), "{declared}");
        // 少了行列、或者行列不对，都要说清楚。
        assert_eq!(hover(path, None, Some(3))["isError"], true);
        assert_eq!(hover(path, Some(0), Some(3))["isError"], true);
        assert_eq!(hover(path, Some(200), Some(3))["isError"], true);
        let missing = body(hover(path, Some(200), Some(3)));
        assert!(missing.contains("nothing declared"), "{missing}");

        let _ = std::fs::remove_dir_all(&root);
    }
}
