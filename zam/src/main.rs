mod collections;
mod compiler;
mod desugar;
mod doc;
mod docs;
mod lsp;
mod math;
mod mcp;
mod narrow;
mod native;
mod order;
mod package;
mod project;
mod python;
mod registry;
mod sharing;
mod strings;
mod zh;

use std::path::Path;

fn execute() -> project::Result<()> {
    // `zam run <path> -- a b` 把 `--` 之后的参数原样交给程序，不参与 zam 自己的参数解析。
    let mut raw_args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let program_args = match raw_args.iter().position(|arg| arg == "--") {
        Some(index) => {
            let rest = raw_args.split_off(index + 1);
            raw_args.pop();
            Some(rest)
        }
        None => None,
    };
    let raw_args: Vec<String> = raw_args
        .into_iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if program_args.is_some() && raw_args.first().map(String::as_str) != Some("run") {
        return Err("usage: only zam run accepts program arguments after --".into());
    }
    // `--noconsole`（不要控制台窗口）与 `--icon <文件>`（程序图标）：只对 build 和 run 有意义，
    // 先抽出来，后面的参数个数检查就不用管它们。
    let mut noconsole = false;
    let mut icon: Option<std::path::PathBuf> = None;
    let mut rest = Vec::new();
    let mut flags = raw_args.into_iter();
    while let Some(arg) = flags.next() {
        match arg.as_str() {
            "--noconsole" => noconsole = true,
            "--icon" => {
                let path = flags
                    .next()
                    .ok_or("usage: --icon needs the path of a .ico file")?;
                icon = Some(path.into());
            }
            _ => rest.push(arg),
        }
    }
    let raw_args = rest;
    if (noconsole || icon.is_some())
        && !matches!(raw_args.first().map(String::as_str), Some("build" | "run"))
    {
        return Err("usage: --noconsole and --icon work with zam build and zam run".into());
    }
    let load = |input: &Path| {
        project::Project::load(input).map(|project| project.with_app(noconsole, icon.clone()))
    };
    let json_count = raw_args
        .iter()
        .filter(|arg| arg.as_str() == "--json")
        .count();
    let json = json_count == 1;
    let args: Vec<String> = raw_args
        .iter()
        .filter(|arg| arg.as_str() != "--json")
        .cloned()
        .collect();
    if json_count > 1 {
        return Err("usage: --json may be specified once".into());
    }
    let valid_shape = match args.first().map(String::as_str) {
        Some("check" | "build" | "fmt" | "run") => matches!(args.len(), 1..=2),
        Some("test") => matches!(args.len(), 1..=3),
        Some("update") => matches!(args.len(), 1..=2),
        Some("add") => matches!(args.len(), 2..=4),
        Some("remove") => args.len() == 2,
        Some("search" | "publish") => matches!(args.len(), 1..=2),
        Some("doc") => matches!(args.len(), 1..=3),
        Some("docs") => true,
        Some("new") => {
            args.len() == 2
                || (args.len() == 4 && args[2] == "--template" && args[3] == "ai")
                || (args.len() == 3 && args[2] == "--ai")
        }
        Some("demo" | "lsp" | "mcp" | "upgrade" | "--version" | "-V" | "--help" | "-h") => {
            args.len() == 1
        }
        None => args.is_empty(),
        _ => false,
    };
    let option_as_path = args.get(1).is_some_and(|arg| arg.starts_with('-'));
    let missing_command = raw_args.first().is_some_and(|arg| arg == "--json");
    if !valid_shape || option_as_path || missing_command {
        return Err(
            "usage: zam <check|build|run|test|fmt|new|add|remove|update|search|publish|doc|docs> [project|file] [--template ai]"
                .into(),
        );
    }
    let input = Path::new(args.get(1).map(String::as_str).unwrap_or("."));
    if json {
        // ponytail: 只有 check/build 会产生诊断；其余命令直接拒绝，避免静默忽略。
        let outcome = match args.first().map(String::as_str) {
            Some("check") => project::Project::load(input).and_then(|project| project.check()),
            Some("build") => {
                load(input).and_then(|project| project.build(&project::cache_dir()).map(|_| ()))
            }
            _ => return Err("--json is only supported by check and build".into()),
        };
        println!(
            "{}",
            report(
                args.first().map(String::as_str).unwrap(),
                &input.display().to_string(),
                &outcome
            )
        );
        // 失败时 main 仍会把人类可读的一行写到 stderr，stdout 保持是合法 JSON。
        return outcome;
    }
    match args.first().map(String::as_str) {
        Some("check") => {
            let project = project::Project::load(input)?;
            project.check()?;
            println!("CHECK OK {}", project.name);
        }
        Some("build") => {
            load(input)?.build(&project::cache_dir())?;
        }
        Some("fmt") => format_sources(input)?,
        // `zam add <名字>`（索引里的最新版本）、`zam add <名字> <版本范围>`、
        // `zam add <名字> <git 地址|本地目录> [rev]`：在当前目录的 zam.toml 里加一个依赖并拉取。
        Some("add") => {
            let name = &args[1];
            let store = project::cache_dir().join("packages");
            let source = match args.get(2) {
                None => package::Source::Registry(registry::Requirement::parse(&format!(
                    "^{}",
                    package::latest(&store, name)?
                ))?),
                Some(location) if args.len() == 3 && requirement_like(location) => {
                    package::Source::Registry(registry::Requirement::parse(location)?)
                }
                Some(location) if Path::new(location).is_dir() => {
                    if args.len() == 4 {
                        return Err("a path dependency takes no rev".into());
                    }
                    package::Source::Path(location.into())
                }
                Some(location) => package::Source::Git {
                    url: location.clone(),
                    rev: args.get(3).cloned().unwrap_or_else(|| "HEAD".into()),
                },
            };
            change_manifest(|manifest| package::add(manifest, name, &source))?;
            match &source {
                package::Source::Registry(requirement) => eprintln!("ADD {name} {requirement}"),
                _ => eprintln!("ADD {name}"),
            }
        }
        Some("remove") => {
            change_manifest(|manifest| package::remove(manifest, &args[1]))?;
            eprintln!("REMOVE {}", args[1]);
        }
        Some("search") => search(args.get(1).map(String::as_str).unwrap_or(""))?,
        Some("publish") => publish(input)?,
        Some("update") => {
            project::Project::load_updating(input)?;
            let lock = project::Project::manifest_path(input).with_file_name("zam.lock");
            eprintln!("UPDATE {}", lock.display());
        }
        // `zam test [project|file] [名字里的一段]`：运行 test_ 开头的函数，有失败时退出码非零。
        Some("test") => {
            let project = project::Project::load(input)?;
            let failed = project.test(&project::cache_dir(), args.get(2).map(String::as_str))?;
            if failed > 0 {
                return Err(format!("{failed} test(s) failed"));
            }
        }
        // `zam doc [project|file] [输出目录]`：从 pub 声明与 `#` 注释生成 API 页面。
        Some("doc") => {
            // `zam doc json`：想看手册，少写了一个 s。
            if !input.exists() && args.get(1).is_some_and(|word| docs::lookup(word).is_ok()) {
                return Err(format!(
                    "{}: no such file or folder; zam docs {} prints the reference",
                    args[1], args[1]
                ));
            }
            let project = project::Project::load(input)?;
            let page = doc::html(&project);
            let directory = Path::new(args.get(2).map(String::as_str).unwrap_or("docs"));
            std::fs::create_dir_all(directory)
                .map_err(|e| format!("{}: {e}", directory.display()))?;
            let file = directory.join("index.html");
            std::fs::write(&file, page).map_err(|e| format!("{}: {e}", file.display()))?;
            eprintln!("DOC {}", file.display());
        }
        Some("new") if args.len() == 2 => new_project(input, false)?,
        Some("new") if args.len() == 4 && args[2] == "--template" && args[3] == "ai" => {
            new_project(input, true)?
        }
        Some("new") if args.len() == 3 && args[2] == "--ai" => new_project(input, true)?,
        Some("new") => return Err("usage: zam new <directory> [--template ai]".into()),
        Some("run") => {
            // 源码后缀统一为 .zm；其余已存在的文件按原生产物直接执行。
            let source = input.extension().is_some_and(|ext| ext == "zm");
            let artifact = if input.is_file() && !source { input.into() }
                else { load(input)?.build(&project::cache_dir())? };
            project::run_artifact(&artifact, &program_args.unwrap_or_default())?;
        }
        // `zam docs [主题|函数|错误码|几个词]`：给 AI 和人看的手册，与 MCP 的 docs 工具同一份。
        Some("docs") => print!("{}", docs::lookup(&args[1..].join(" "))?),
        Some("demo") if args.len() == 1 => demo()?,
        Some("lsp") => lsp::run()?,
        Some("mcp") => mcp::run()?,
        // 用 npm、Bun 装的 zam 由 npm 包里的启动器处理 `zam upgrade`（编译器不在运行时才能替换它）；
        // 走到这里说明是安装脚本或源码装的。
        Some("upgrade") => println!("zam {}: to get updates with one command, install Zamak with npm:\n  npm install -g @veyralux/zamak\nthen run `zam upgrade`. If you installed it with the install script, run the script again.", env!("CARGO_PKG_VERSION")),
        Some("--version") | Some("-V") => println!("{}", env!("CARGO_PKG_VERSION")),
        None | Some("--help") | Some("-h") => print!("{}", zh::help(env!("CARGO_PKG_VERSION"))),
        _ => return Err("usage: zam <check|build|run|test|fmt|new|add|remove|update|search|publish|doc|docs> [project|file]".into()),
    }
    Ok(())
}

/// `zam add` 的第二个参数是版本范围（`^1.2`、`1.0`、`>=1, <2`、`*`）而不是地址或目录。
fn requirement_like(text: &str) -> bool {
    !Path::new(text).exists()
        && text
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || "^~=<>*".contains(c))
}

/// 改当前目录的 zam.toml，再重新加载项目（拉取依赖、更新 zam.lock）。失败时把 zam.toml 与
/// zam.lock 恢复原样，不留下坏掉的依赖。
fn change_manifest(edit: impl FnOnce(&Path) -> project::Result<()>) -> project::Result<()> {
    let manifest = project::Project::manifest_path(Path::new("."));
    let original = std::fs::read(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let lock = manifest.with_file_name("zam.lock");
    let original_lock = std::fs::read(&lock).ok();
    let result = edit(&manifest).and_then(|()| project::Project::load(Path::new(".")).map(|_| ()));
    if result.is_err() {
        let _ = std::fs::write(&manifest, original);
        match original_lock {
            Some(bytes) => {
                let _ = std::fs::write(&lock, bytes);
            }
            None => {
                let _ = std::fs::remove_file(&lock);
            }
        }
    }
    result
}

/// `zam search [词]`：列出索引里名字或介绍含这个词的包。
fn search(word: &str) -> project::Result<()> {
    let mut index = registry::Index::new(&project::cache_dir().join("packages"));
    let word = word.to_lowercase();
    let mut found = 0;
    for name in index.names()? {
        let entry = index.entry(&name)?;
        if !name.contains(&word) && !entry.description.to_lowercase().contains(&word) {
            continue;
        }
        let latest = entry
            .best(|_| true)
            .map_or("-".to_owned(), |release| release.version.to_string());
        println!("{name} {latest}  {}", entry.description);
        found += 1;
    }
    if found == 0 {
        eprintln!("no packages match {word:?} in {}", index.location);
    }
    Ok(())
}

/// `zam publish [项目]`：检查包能用、版本已打标签并推送，然后生成索引条目。索引是本地目录时
/// 直接写进去；否则把条目打到 stdout，由作者向索引仓库提 pull request。
fn publish(input: &Path) -> project::Result<()> {
    let project = project::Project::load(input)?;
    project.check()?;
    let name = &project.name;
    let version = project
        .version
        .ok_or("add version = \"0.1.0\" under [project] in zam.toml before publishing")?;
    let manifest = package::manifest(&project::Project::manifest_path(input), true)?;
    if let Some(dependency) = manifest
        .dependencies
        .iter()
        .find(|(_, source)| matches!(source, package::Source::Path(_)))
        .map(|(name, _)| name)
    {
        return Err(format!(
            "published packages cannot have path dependencies; publish {dependency} too and depend on its version"
        ));
    }
    let root = std::fs::canonicalize(&project.root).map_err(|e| e.to_string())?;
    let top = package::git(&["rev-parse", "--show-toplevel"], Some(&root))
        .map_err(|_| "publish a package from a git repository; run git init and commit it first")?;
    if std::fs::canonicalize(&top).ok().as_deref() != Some(root.as_path()) {
        return Err("zam.toml must be at the root of its git repository to publish it".into());
    }
    // 包自己的 zam.lock 不影响依赖它的项目（它们按自己的锁文件选版本），不算未提交的改动。
    let changes: Vec<String> = package::git(&["status", "--porcelain"], Some(&root))?
        .lines()
        .filter(|line| !line.ends_with("zam.lock"))
        .map(str::to_owned)
        .collect();
    if !changes.is_empty() {
        return Err(format!(
            "commit your changes before publishing; uncommitted: {}",
            changes[..changes.len().min(5)].join(", ")
        ));
    }
    let tag = format!("v{version}");
    let commit = package::git(
        &["rev-parse", "--verify", &format!("{tag}^{{commit}}")],
        Some(&root),
    )
    .map_err(|_| format!("tag the version first: git tag {tag} && git push origin {tag}"))?;
    let remote = package::git(&["remote", "get-url", "origin"], Some(&root))
        .map_err(|_| "add the public repository as the origin remote before publishing")?;
    let repository = public_url(&remote);
    let pushed = package::git(
        &[
            "ls-remote",
            "origin",
            &format!("refs/tags/{tag}"),
            &format!("refs/tags/{tag}^{{}}"),
        ],
        Some(&root),
    )
    .unwrap_or_default();
    if !pushed.lines().any(|line| line.starts_with(&commit)) {
        return Err(format!("push the tag first: git push origin {tag}"));
    }
    let mut index = registry::Index::new(&project::cache_dir().join("packages"));
    let existing = index.find(name)?;
    let quote = |text: &str| toml::Value::from(text).to_string();
    let release = format!("\n[[versions]]\nversion = \"{version}\"\ncommit = \"{commit}\"\n");
    let text = match &existing {
        Some(entry) => {
            if entry.repository != repository {
                return Err(format!(
                    "the name {name} is already taken by {} in the package index; choose another name",
                    entry.repository
                ));
            }
            if entry.versions.iter().any(|old| old.version == version) {
                return Err(format!(
                    "{name} {version} is already published; raise version in zam.toml and tag it"
                ));
            }
            index.raw(name)?.unwrap_or_default().trim_end().to_owned() + "\n" + &release
        }
        None => format!(
            "name = {}\ndescription = {}\nrepository = {}\n{release}",
            quote(name),
            quote(project.description.as_deref().unwrap_or("")),
            quote(&repository),
        ),
    };
    if project.description.as_deref().unwrap_or("").is_empty() {
        eprintln!("WARNING add description = \"...\" under [project] so people can find {name} with zam search");
    }
    if let Some(dir) = index.local() {
        let path = dir.join("packages").join(format!("{name}.toml"));
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!("PUBLISH {} {version} -> {}", name, path.display());
    } else {
        print!("{text}");
        eprintln!(
            "PUBLISH {name} {version}: open a pull request to {} that {} packages/{name}.toml with the text above",
            index.location,
            if existing.is_some() { "replaces" } else { "adds" }
        );
    }
    Ok(())
}

/// 远程地址换成别人能克隆的 https 地址：`git@github.com:a/b.git` → `https://github.com/a/b.git`。
fn public_url(remote: &str) -> String {
    match remote
        .strip_prefix("git@")
        .and_then(|rest| rest.split_once(':'))
    {
        Some((host, path)) => format!("https://{host}/{path}"),
        None => remote.trim_end_matches('/').to_owned(),
    }
}

/// Skill 的 description：告诉助手什么时候加载它。
const SKILL_DESCRIPTION: &str = "Write, check, fix, and run Zamak code (.zm files, zam.toml projects). Use it whenever you read or change Zamak source, read zam diagnostics, or run zam commands.";

/// 给 AI 编程助手的说明：先看核心页，再按需查，改完就检查。手册不抄进来：`zam docs` 随
/// 装着的 zam 更新，抄一份既占上下文又会过时。
fn agent_guide() -> String {
    format!(
        "# Working on this Zamak project\n\n\
         Zamak has Python's syntax and static types, and compiles to native executables. Much of what you know about Python carries over, and the rest is in `zam docs`, which describes the language as `zam {}` implements it.\n\n\
         ## Before you write Zamak\n\n\
         Run `zam docs`. It prints one page: the syntax, how Zamak differs from Python, and the topics you can look up. Then look up what you're about to use:\n\n\
         ```sh\n\
         zam docs http            # a topic or a module\n\
         zam docs json.loads      # a function or a type\n\
         zam docs ZM301           # an error code\n\
         zam docs read a file     # a few words\n\
         ```\n\n\
         Look up a module before you use it for the first time: the names follow Python, but which calls can fail and what they return can differ. Use only what the docs or the compiler confirm.\n\n\
         ## After every change\n\n\
         1. Run `zam check --json .`. Each diagnostic has `file`, `line`, `column`, a `code` such as `ZM301`, a `message`, and usually a `suggestion`.\n\
         2. Fix what it reports and check again. Syntax errors come one at a time; type and ownership errors come one per function, so you can fix several functions in one pass.\n\
         3. Run `zam test .` if the project has tests: functions named `test_...` that use `assert condition`.\n\
         4. Run `zam fmt .`, then `zam run .` to see the program work.\n\n\
         If your client loads `.mcp.json`, the same steps are the tools `docs`, `check`, `test`, `format`, and `run`. `check` and `run` also take a snippet as `code`, which is the quickest way to try something out.\n\n\
         To add a library, run `zam add NAME` (from the package index) or `zam add NAME GIT_URL [REV]`, then write `use NAME`.\n",
        env!("CARGO_PKG_VERSION"),
    )
}

/// 生成一个最小可运行的项目骨架。目标目录已存在就拒绝，不覆盖任何用户文件。
fn new_project(directory: &Path, ai_template: bool) -> project::Result<()> {
    let name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("project name must be UTF-8")?;
    if !project::identifier(name) {
        return Err("project name must be an identifier".into());
    }
    if directory.exists() {
        return Err(format!("{}: already exists", directory.display()));
    }
    let mut files = vec![
        (
            directory.join("zam.toml"),
            format!("[project]\nname = \"{name}\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n"),
        ),
        (
            directory.join("src/main.zm"),
            "fn main():\n    println(\"hello from zamak\")\n".to_string(),
        ),
        (directory.join(".gitignore"), "build/\n".to_string()),
    ];
    if ai_template {
        // 给 AI 编程助手的说明：Claude Code 读 Skill，Codex、Cursor、Copilot 等读 AGENTS.md。
        // 两份内容相同。
        let guide = agent_guide();
        files.push((
            directory.join(".claude/skills/zamak/SKILL.md"),
            format!("---\nname: zamak\ndescription: {SKILL_DESCRIPTION}\n---\n\n{guide}"),
        ));
        files.push((directory.join("AGENTS.md"), guide));
        // MCP：Claude Code、Cursor 等读 `.mcp.json`，启动 `zam mcp`，助手就能直接调用检查、运行、查文档。
        files.push((directory.join(".mcp.json"), mcp::project_config()));
        files.push((
            directory.join("README.md"),
            format!("# {name}\n\nA Zamak project. Your AI coding agent reads `AGENTS.md` (or the Claude Code skill in `.claude/skills/zamak`) for how to look up the language and check its work, and `.mcp.json` starts `zam mcp` so it can call the Zamak tools directly.\n\n```sh\nzam check --json .\nzam fmt .\nzam build .\nzam run .\nzam test .\n```\n"),
        ));
    }
    for (path, text) in files {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        eprintln!("NEW {}", path.display());
    }
    Ok(())
}

/// 就地重排缩进；只写真正变了的文件，改动过的路径打到 stderr（与构建进度一致）。
fn format_sources(input: &Path) -> project::Result<()> {
    // 先解析一遍：语法就不成立的代码不格式化，免得把错误改得更难看。
    let project = project::Project::load_for_format(input)?;
    for path in project.module_paths() {
        let source =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let formatted =
            compiler::format(&source).map_err(|e| format!("{}: {e}", path.display()))?;
        if formatted != source {
            std::fs::write(&path, &formatted).map_err(|e| format!("{}: {e}", path.display()))?;
            eprintln!("FORMAT {}", path.display());
        }
    }
    Ok(())
}

///把一次命令的结果渲染成一行 JSON，供编辑器等工具读取。
fn report(command: &str, entry: &str, outcome: &project::Result<()>) -> String {
    let items = match outcome {
        Ok(()) => String::new(),
        Err(error) => diagnostics(entry, error)
            .iter()
            .map(|(_, diagnostic)| item(diagnostic))
            .collect::<Vec<_>>()
            .join(","),
    };
    format!(
        "{{\"command\":\"{command}\",\"ok\":{},\"diagnostics\":[{items}]}}",
        outcome.is_ok()
    )
}

struct Diagnostic {
    file: String,
    line: Option<usize>,
    column: Option<usize>,
    function: Option<String>,
    code: &'static str,
    category: &'static str,
    message: String,
    suggestion: Option<&'static str>,
}

/// ponytail: 诊断目前是拼好的文本（`project::Result<T> = Result<T, String>`），这里按既有格式
/// 反解成字段；等更多消费者（LSP、CI 注解）出现时，再改成贯穿编译器的结构化 Diagnostic。
fn diagnostic(entry: &str, error: &str) -> Diagnostic {
    let (file, rest) = match error.split_once(": line ") {
        Some((head, tail)) => (head.to_string(), format!("line {tail}")),
        None => (entry.to_string(), error.to_string()),
    };
    let (position, rest) = match rest.split_once(": ") {
        Some((head, tail)) if head.starts_with("line ") => (head.to_string(), tail.to_string()),
        _ => (String::new(), rest),
    };
    let (line, column) = match position.split_once(", ") {
        Some((line, column)) => (
            line.strip_prefix("line ")
                .and_then(|n| n.trim().parse().ok()),
            column
                .strip_prefix("column ")
                .and_then(|n| n.trim().parse().ok()),
        ),
        None => (None, None),
    };
    let (function, message) = match rest.split_once(": ") {
        Some((head, tail)) => {
            let mut parts = head.split(':');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(module), Some(name), None)
                    if identifier(module, true) && identifier(name, false) =>
                {
                    (Some(format!("{module}:{name}")), tail.to_string())
                }
                _ => (None, rest.clone()),
            }
        }
        None => (None, rest.clone()),
    };
    let message = with_python_hint(message);
    // 模块解析期的错误在整条信息里只带 `模块:`（没有函数名），上面的 `模块:函数:` 分支认不出来，
    // `message` 会留着这个前缀；classify 按句子开头匹配，先去掉它再分。
    let body = match message.split_once(": ") {
        Some((head, tail)) if identifier(head, true) => tail.to_owned(),
        _ => after_instance(&message).unwrap_or(&message).to_owned(),
    };
    let (code, category, suggestion) = classify(&body);
    Diagnostic {
        file,
        line,
        column,
        function,
        code,
        category,
        message,
        suggestion,
    }
}

/// 报错开头是泛型副本的名字（`json.decode[ui.Label]: ...`）时，返回名字后面的部分。名字的
/// 结尾按方括号配对来找：类型里可能有 `: `，例如 `json.encode[{string: i64}]`。
fn after_instance(message: &str) -> Option<&str> {
    let open = message.find('[')?;
    if !message[..open]
        .split('.')
        .all(|part| identifier(part, false))
    {
        return None;
    }
    let mut depth = 0;
    for (at, c) in message[open..].char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return message[open + at + 1..].strip_prefix(": ");
                }
            }
            _ => {}
        }
    }
    None
}

/// 把 Python 的内置名写成未知函数/变量时，在报错末尾补上 Zamak 的写法。
fn with_python_hint(message: String) -> String {
    let after = |prefixes: &[&str]| {
        let at = |prefix: &&str| message.rsplit_once(*prefix).map(|(_, name)| name);
        prefixes.iter().find_map(at)
    };
    if let Some(name) = after(&["missing module ", "no variable or module is named "]) {
        let hint = if project::std_module(name) {
            "standard library modules need no `use`, and their full name starts with std/"
        } else if let Some(hint) = python::module(name) {
            hint
        } else {
            return message;
        };
        return format!("{message}; {hint}");
    }
    if let Some((head, name)) = message.rsplit_once("unknown function ") {
        // 模块里没有这个函数时，后面列着它有的函数；知道该怎么写就直接说。
        let name = name.split("; ").next().unwrap_or(name);
        return match python::function(name) {
            Some(hint) => format!("{head}unknown function {name}; {hint}"),
            None => message,
        };
    }
    if message.contains("; the closest names are ") {
        return message;
    }
    let name = after(&["unknown variable "]);
    let hint = match name {
        // `let json = json.loads(text)?`：整个函数里 json 都是这个变量。
        Some(name) if message.contains("unknown variable ") && project::std_module(name) => {
            "a variable with the name of a standard library module hides the module in its whole function, so give the variable another name"
        }
        Some("self") => "methods take the value as a normal parameter, such as fn area(p: &Point)",
        Some(name) => match python::name(name) {
            Some(hint) => hint,
            None => return message,
        },
        None => return message,
    };
    format!("{message}; {hint}")
}

/// 找不到模块时的建议。模块名单与标准库是否一致由测试检查。
const STD_MODULES: &str = "check the spelling; your own modules are .zm files next to this one, and the standard library has base64, bigint, bytes, cli, csv, datetime, env, fmt, fs, hashlib, http, image, io, json, math, net, path, process, random, re, sqlite, string, thread, time, ui, widgets and zlib";

fn classify(message: &str) -> (&'static str, &'static str, Option<&'static str>) {
    // print 的 sep= 与 end=（同 Python）；println 名字就说了换行，没有 end=。
    if message.contains("always ends the line, so it takes no end=") {
        return (
            "ZM200",
            "type",
            Some("to end the line with something else, use print(..., end=\"\"), as in Python"),
        );
    }
    if message.contains("= takes a string literal or a variable") {
        return (
            "ZM200",
            "type",
            Some("write it as a string, such as sep=\", \" or end=\"\", or put it in a variable first"),
        );
    }
    // `sorted(xs, key=f)` 一类调用写错。
    if message.contains("key= must return a value with an order") {
        return (
            "ZM200",
            "type",
            Some("return a field that has an order, such as key=fn(p): p.age"),
        );
    }
    if message.contains("takes a list, a set, a dict or a string") {
        return (
            "ZM200",
            "type",
            Some("put single values in a list, such as sorted([a, b])"),
        );
    }
    if message.contains("key= takes a fn") {
        return (
            "ZM200",
            "type",
            Some("write the key as fn(x): ..., or pass the name of a function that takes one item"),
        );
    }
    if message.contains("sort changes the list in place") {
        return (
            "ZM200",
            "type",
            Some("put the list in a variable first, or use sorted(...) to get a new list"),
        );
    }
    // 关键字实参与默认值：调用写法与参数表对不上。
    if message.contains("keyword argument")
        || message.contains("by name, such as")
        || message.contains("missing argument")
        || message.contains("multiple values for argument")
        || message.contains("positional argument follows")
        || message.contains("positional arguments only")
        || message.contains("a set has no")
        || message.contains("to satisfy the bound")
        || message.contains("does not satisfy")
        || message.contains("is an interface;")
        || message.contains("interface value cannot be copied")
        || message.contains("interface method")
        || message.contains("interface names must")
        || message.contains("interface ")
            && (message.contains("lists its methods")
                || message.contains("contains only method signatures")
                || message.contains("needs at least one method")
                || message.contains("cannot have type parameters"))
        || message.contains("a bound names an interface")
    {
        return (
            "ZM200",
            "type",
            Some("pass positional arguments first, then name=value for the parameters you want to set"),
        );
    }
    // C 句柄：只能由 extern fn 产生，不能复制。
    if message.contains("is a C handle")
        || message.contains("C handle cannot be copied")
        || message.contains("C handle type names")
    {
        return (
            "ZM200",
            "type",
            Some("get C handles from an extern fn and share them as &value"),
        );
    }
    if message.contains("unsupported set literal") || message.contains("unsupported map key type") {
        return ("ZM200", "type", None);
    }
    // 报错里已经写了怎么改。
    if message.contains("inside the dict") {
        return ("ZM422", "ownership", None);
    }
    if [
        "get does not store its default",
        "get(k) without a default",
        "dict.fromkeys",
        "del removes an item",
        "update changes the dict or set",
        "update takes a",
        "merges two dicts",
        "needs a set on both sides",
        "does not work on dicts",
        "is called as",
        "it takes only sep=, maxsplit=",
        "it takes only rel_tol=, abs_tol=",
        "a string or a tuple of strings",
        "strings are UTF-8, so encode",
        "std/string has the constants",
        "a constant does not fit in i64",
        "a constant is shifted by",
        "division by zero in a constant",
        "negative exponent in an integer power",
        "x ** y: ",
        "a type can only be joined with None",
        "a type that can be None is written",
        "a borrow can't be None",
        "write None last",
        "needs a default value because an earlier",
        "a default value is a constant",
        "use the same type arguments in the field",
    ]
    .iter()
    .any(|text| message.contains(text))
    {
        return ("ZM200", "type", None);
    }
    if [
        "Zamak has no ",
        "two strings stand side by side",
        "a + in front of a value",
        "a struct has no base class",
        "a variant has no number",
        "an error type goes after ->",
        "unknown decorator ",
        "constant names are written in UPPER_CASE",
        "expected use, const, struct, enum, fn or extern fn declaration; ",
        "; put each statement on its own line",
        "; write a if test else b",
        "assign each variable on its own line",
        "a short function is written fn(x): x + 1",
        "; declare a variable with let ",
        "; call it without the !",
        "; leave out case and write only the value",
        "a string on a line of its own does nothing",
    ]
    .iter()
    .any(|text| message.contains(text))
    {
        return ("ZM110", "syntax", None);
    }
    if [
        " needs a type, such as ",
        "takes a fixed number of parameters",
        "cannot infer the type of None",
        "into the arguments of ",
        "let cannot take the rest",
        "gives its values one at a time",
        "declares no return type",
        "has no self parameter",
        "so it cannot be indexed",
        "json.dumps takes a Json value",
    ]
    .iter()
    .any(|text| message.contains(text))
    {
        return ("ZM200", "type", None);
    }
    if message.contains("cannot assign to a slice") || message.contains("cannot delete a slice") {
        return ("ZM900", "unsupported", None);
    }
    if message.contains("a string cannot be changed in place")
        || message.contains("an assignment inside a block can't replace it")
    {
        return ("ZM302", "ownership", None);
    }
    if message.contains("no closing quote on its line") {
        return ("ZM110", "syntax", None);
    }
    if message.contains("this string has no f prefix") {
        return (
            "ZM110",
            "syntax",
            Some("put f right before the opening quote"),
        );
    }
    // 字符串字面量里的插值与格式说明：都是字面量写法的问题，按语法错误给位置与改法。
    if message.contains("in string literal")
        || message.contains("f\"...\" string has a")
        || message.contains("in string interpolation")
        || message.contains("in interpolation")
        || message.contains("unsupported interpolation")
        || message.contains("unsupported format")
        || message.contains("decimals after the dot")
        || message.contains("takes decimals in a format")
        || message.contains("format width")
        || message.contains("when it has a format")
        || message.contains("format precision")
        || message.contains("significant digits in Python")
        || message.contains("the format type")
        || message.contains("to group hexadecimal")
        || message.contains("adds a 0x, 0o or 0b prefix")
        || message.contains("thousands separators need a number")
    {
        return (
            "ZM110",
            "syntax",
            Some(
                "in an f-string, {value} inserts a value, {{ and }} are literal braces, and a format goes after a colon, such as {x:.2f} or {x:>5}",
            ),
        );
    }
    if message.contains("index requires an array, list or map") {
        return (
            "ZM200",
            "type",
            Some("index a list, array or map; slice a string instead"),
        );
    }
    if message.contains("unexpected character") || message.contains("comments start with #") {
        (
            "ZM100",
            "syntax",
            Some("remove or replace the unsupported character"),
        )
    } else if message.contains("unknown escape \\")
        || message.contains("octal escapes such as")
        || message.contains("hex digits")
        || message.contains("escape is not a valid Unicode character")
        || message.contains("bytes literals take")
        || message.contains("bytes literals hold ASCII")
    {
        (
            "ZM101",
            "syntax",
            Some("use a supported escape such as `\\n`, `\\t`, `\\\"`, `\\\\`, `\\0`, or `\\x41`"),
        )
    } else if message.contains("over bytes is not supported") {
        (
            "ZM200",
            "type",
            Some("loop over the indexes and assign b[i] = value"),
        )
    } else if message.contains("use after move") {
        (
            "ZM301",
            "ownership",
            Some("to use a value again, write copy(x) where it was moved, or take it as a borrow, such as fn show(xs: &[i64])"),
        )
    } else if message.contains("borrow escape") {
        (
            "ZM422",
            "ownership",
            Some("keep references in call arguments; store or return an owned value"),
        )
    } else if message.contains("borrow type mismatch") {
        (
            "ZM423",
            "ownership",
            Some("match the borrow type to the parameter declaration"),
        )
    } else if message.contains("cannot mutably borrow immutable") {
        (
            "ZM424",
            "ownership",
            (!message.contains("; ")).then_some("declare the variable with `let mut` to change it"),
        )
    } else if message.contains("expected explicit borrow") {
        (
            "ZM425",
            "ownership",
            Some("pass `&value` for a shared borrow or `&mut value` for an exclusive borrow"),
        )
    } else if message.contains("borrowed by an enclosing for loop") {
        (
            "ZM421",
            "ownership",
            Some("finish the loop or the borrow first: collect the changes in another list, then apply them after the loop"),
        )
    } else if message.contains("so its loop variable is a copy") {
        (
            "ZM421",
            "ownership",
            Some("walk the indexes instead: for i in range(len(xs)):"),
        )
    } else if message.contains("could add a key") {
        (
            "ZM421",
            "ownership",
            Some(
                "assign only to the loop's own key, or walk a copy of the keys: for k in list(d):",
            ),
        )
    } else if message.starts_with("cannot assign immutable value ") && message.contains("; ") {
        ("ZM302", "ownership", None)
    } else if message.contains("borrow") || message.contains("borrowed") {
        (
            "ZM421",
            "ownership",
            Some("avoid overlapping moves or exclusive borrows in the same call"),
        )
    } else if message.starts_with("missing return") {
        (
            "ZM510",
            "control_flow",
            Some("end every path of the fn body with a value or a return statement"),
        )
    } else if message.contains("does not cover") || message.contains("unreachable match arm") {
        (
            "ZM511",
            "control_flow",
            Some("add an arm for each missing variant or a final `_:` arm, and remove arms after `_`"),
        )
    } else if message.contains("match patterns are literals such as")
        || message.contains("match requires an enum value, or literal patterns")
    {
        (
            "ZM511",
            "control_flow",
            Some(
                "a match subject is an enum, i64, f64, bool or string; give each arm a literal pattern such as `1:`, `\"go\":` or a variant name",
            ),
        )
    } else if message.contains("propagate the error") {
        (
            "ZM500",
            "error_handling",
            Some("`?` passes the error to the caller, so the function must declare the same error type; otherwise handle it with `catch`"),
        )
    } else if message.contains("fallible call") {
        (
            "ZM500",
            "error_handling",
            Some("handle the call with `?` or a `catch` block"),
        )
    } else if message.contains("unsupported error type") {
        (
            "ZM509",
            "error_handling",
            Some("use a string, a struct or an enum as the error type, such as `T!string` or `T!ParseError`"),
        )
    } else if message.contains("f64 literal is out of range") {
        (
            "ZM600",
            "arithmetic",
            Some("use an f64 literal no larger than 1.7976931348623157e308"),
        )
    } else if message.contains("literal overflow") {
        (
            "ZM600",
            "arithmetic",
            Some("use a literal that fits in `i64` (max 9223372036854775807)"),
        )
    } else if message.contains("overflow") || message.contains("division by zero") {
        (
            "ZM600",
            "arithmetic",
            Some("check the input range before arithmetic or division"),
        )
    } else if message.contains("array index") {
        (
            "ZM406",
            "bounds",
            Some("ensure the index is within the declared array length"),
        )
    } else if message.contains("arrays are only supported as local values")
        || message.contains("only [i64; N] arrays are supported")
        || message.contains("array length must be")
        || message.contains("invalid array length")
    {
        (
            "ZM200",
            "type",
            Some(
                "fixed arrays are written [T; N] with a length from 1 to 1024 and declared as local values, and [T] is a growable list",
            ),
        )
    } else if message.starts_with("test function ") || message.contains(": test function ") {
        (
            "ZM200",
            "type",
            Some(
                "declare tests as fn test_name(): or fn test_name() -> !string: with no parameters",
            ),
        )
    } else if message.contains("cannot be used as a value")
        || message.contains("function values cannot")
        || message.contains("argument count mismatch")
    {
        (
            "ZM200",
            "type",
            Some("match the function type: the same parameter count and types, and no !E"),
        )
    } else if message.contains("is already declared") {
        (
            "ZM204",
            "name",
            Some("rename the parameter; Zamak does not allow shadowing"),
        )
    } else if message.contains("anonymous fn holds one expression") {
        (
            "ZM110",
            "syntax",
            Some("keep fn(...): on one line, or declare a named fn and pass its name"),
        )
    } else if message.contains("cannot infer ")
        || message.contains("type argument")
        || message.contains("is not generic")
    {
        (
            "ZM200",
            "type",
            Some("write the type arguments in an annotation, such as let x: Option[i64] = Option.None"),
        )
    } else if message.contains("type mismatch") {
        // 报错自己写了改法（分号后面那句）时，不再加一句笼统的。
        let own_advice = message.contains("; ");
        (
            "ZM200",
            "type",
            (!own_advice).then_some("match the expression type to the declared type"),
        )
    } else if message.contains("would hold no value") {
        (
            "ZM200",
            "type",
            Some("drop the let and call the function as a statement"),
        )
    } else if message.contains(" is private to ") {
        (
            "ZM205",
            "name",
            Some("fields that start with _ belong to the module that defines the struct; use its methods instead"),
        )
    } else if message.contains(" has private fields, so only ") {
        (
            "ZM205",
            "name",
            Some("get the value from a function of its module instead of building it"),
        )
    } else if message.contains(" has private fields, so it can't be written as JSON") {
        (
            "ZM205",
            "name",
            Some(
                "convert it to strings, numbers or a struct of your own before passing it to json",
            ),
        )
    } else if message.contains(" is read-only outside ") {
        (
            "ZM205",
            "name",
            Some("a struct with private fields can only be changed by its own module; build a new value instead"),
        )
    } else if message.ends_with(" is private") {
        (
            "ZM205",
            "name",
            Some("mark the function pub in its module, or call a public function instead"),
        )
    } else if message.contains("private method ")
        || message.contains("private constant ")
        || message.ends_with("private struct")
    {
        (
            "ZM205",
            "name",
            Some("mark it pub in its module, or use a public item instead"),
        )
    } else if message.contains("unknown field ") {
        (
            "ZM202",
            "name",
            (!message.contains("; "))
                .then_some("check the field name against the struct declaration"),
        )
    } else if message.contains("missing struct field ") {
        ("ZM202", "name", Some("give every field a value"))
    } else if message.contains("unknown variable ")
        || message.contains("unknown function ")
        || message.contains("unknown struct")
        || message.contains("unknown type ")
        || message.contains("reserved type name")
        || message.contains("unknown variant ")
        || message.contains("unknown method ")
    {
        // 报错自己写了改法（分号后面那句）时，不再加一句笼统的。
        let own_advice = message.contains("; ");
        (
            "ZM201",
            "name",
            (!own_advice).then_some("check the name, declaration, and module import"),
        )
    } else if message.contains("import takes a module name")
        || message.contains("a module keeps its own name")
        || (message.contains("from ") && message.contains(" import isn't supported"))
    {
        ("ZM203", "name", None)
    } else if message.contains("missing module ")
        || message.contains("no variable or module is named ")
    {
        if message.contains("; ") {
            return ("ZM203", "name", None);
        }
        // `use std/str`、`use greeting`：模块不存在，或者名字写错了。
        ("ZM203", "name", Some(STD_MODULES))
    } else if message.contains("ambiguous import for ")
        || message.contains("missing or ambiguous struct import")
        || message.contains("ambiguous string import")
        || message.contains(" requires use ")
    {
        (
            "ZM203",
            "name",
            Some("check the matching `use` import; add it if missing or disambiguate modules with the same alias"),
        )
    } else if message.contains("recursive struct layout") {
        ("ZM200", "type", None)
    } else if message.starts_with("duplicate ") {
        (
            "ZM204",
            "name",
            Some("remove or rename the duplicate declaration"),
        )
    } else if message.contains("declared inside a function")
        || message.contains("cannot call itself")
        || message.contains("cannot be declared mut")
    {
        (
            "ZM200",
            "type",
            Some("declare the fn at the top level of the module; a fn inside a function cannot be generic, fail, call itself or be reassigned yet"),
        )
    } else if message.contains("needs no ? or catch") {
        (
            "ZM500",
            "error_handling",
            Some("remove the ? or catch; only calls whose function type has !E can fail"),
        )
    } else if message.starts_with("cannot assign immutable value ")
        || message.contains("cannot assign to the constant ")
    {
        (
            "ZM302",
            "ownership",
            Some("declare the binding with `let mut` before assigning it"),
        )
    } else if message.contains("unsupported") && message.contains("extern fn") {
        (
            "ZM900",
            "unsupported",
            Some("extern fn takes i64, f64, bool or &string and returns nothing, i64, f64, bool or string; convert other data in a small C function listed in [native] sources"),
        )
    } else if message.starts_with("extern fn ") || message.contains("expected fn after extern") {
        (
            "ZM110",
            "syntax",
            Some("write extern fn name(params) -> T on one line, with no body, type parameters or error type"),
        )
    } else if message.contains("unsupported") {
        (
            "ZM900",
            "unsupported",
            Some("use a construct listed as supported in `zam --help` or the tutorial"),
        )
    } else if message.contains("blocks are indented, not wrapped in braces") {
        (
            "ZM110",
            "syntax",
            Some("end the line with `:` instead of `{`, indent the block by 4 spaces, and delete the closing `}`"),
        )
    } else if message.contains("indentation contains a tab") {
        (
            "ZM110",
            "syntax",
            Some("run `zam fmt` to replace the tabs with spaces"),
        )
    } else if message.contains("indentation may have been lost") {
        (
            "ZM110",
            "syntax",
            Some("restore the indentation: indent every block 4 spaces under the line that ends with `:`"),
        )
    } else if message.contains("indent") {
        (
            "ZM110",
            "syntax",
            Some("indent the lines of a block 4 spaces deeper than the line ending with `:`, and line up lines of the same block"),
        )
    } else if message.contains("instead of `else if`") {
        (
            "ZM110",
            "syntax",
            Some("write `elif condition:` instead of `else if condition:`"),
        )
    } else if ["instead of `&&`", "instead of `||`", "instead of `!`"]
        .iter()
        .any(|text| message.contains(text))
    {
        (
            "ZM110",
            "syntax",
            Some("logical operators are words: write `a and b`, `a or b`, `not a`"),
        )
    } else if message.contains("was never closed") {
        ("ZM110", "syntax", Some("add the matching closing bracket"))
    } else if message.contains("this line is only a value") {
        (
            "ZM110",
            "syntax",
            Some("use the value in a let or a call, or make the value the only line of the catch block"),
        )
    } else if message.contains("a single `=` assigns") {
        (
            "ZM110",
            "syntax",
            Some("compare with `==`, for example `score == 60`; a single `=` only assigns"),
        )
    } else if message.starts_with("expected")
        || message.contains("unterminated")
        || message.contains("character literal")
    {
        (
            "ZM110",
            "syntax",
            Some("repair the reported token or delimiter, then run `zam check` again"),
        )
    } else {
        ("ZM999", "general", None)
    }
}

/// 诊断里的 `<模块>:<函数>` 前缀只用标识符字符，磁盘路径与普通句子不会误判。
fn identifier(text: &str, slash: bool) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || (slash && c == '/'))
}

fn item(diagnostic: &Diagnostic) -> String {
    // 改法写在报错的分号后面时，也放进 suggestion：读 JSON 的工具只看这一处就够了。
    let advice = || {
        diagnostic
            .message
            .split_once("; ")
            .map(|(_, advice)| advice)
    };
    format!(
        "{{\"file\":{},\"line\":{},\"column\":{},\"function\":{},\"code\":{},\"category\":{},\"message\":{},\"suggestion\":{}}}",
        text(Some(&diagnostic.file)),
        number(diagnostic.line),
        number(diagnostic.column),
        text(diagnostic.function.as_deref()),
        text(Some(diagnostic.code)),
        text(Some(diagnostic.category)),
        text(Some(&diagnostic.message)),
        text(diagnostic.suggestion.or_else(advice)),
    )
}

fn number(value: Option<usize>) -> String {
    value.map_or_else(|| "null".to_string(), |value| value.to_string())
}

fn text(value: Option<&str>) -> String {
    value.map_or_else(
        || "null".to_string(),
        |value| format!("\"{}\"", escape(value)),
    )
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn demo() -> project::Result<()> {
    let root = std::env::temp_dir().join(format!(
        "zam-demo-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let cache = root.join("cache");
    let result = (|| {
        for directory in ["a", "b"] {
            let dir = root.join(directory);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(
                dir.join("hello.zm"),
                "fn main(): println(\"hello from zamak\")\n",
            )
            .map_err(|e| e.to_string())?;
            project::Project::load(&dir.join("hello.zm"))?.build(&cache)?;
        }
        let count = std::fs::read_dir(&cache)
            .map_err(|e| e.to_string())?
            .count();
        if count != 3 {
            return Err("path-independent caching failed".into());
        }
        println!("path-independent content-addressed cache verified");
        Ok(())
    })();
    std::fs::remove_dir_all(&root).map_err(|e| e.to_string())?;
    result
}

fn main() {
    // 检查器和生成器沿着语法树递归，几十项相加的表达式就有几十层。Windows 主线程默认只有 1 MB 栈，
    // 所以在大栈线程里运行（只是预留地址空间，实际用多少占多少）。
    let worker = std::thread::Builder::new()
        .stack_size(project::STACK)
        .spawn(run)
        .expect("start the compiler thread");
    if worker.join().is_err() {
        std::process::exit(101);
    }
}

fn run() {
    if let Err(error) = execute() {
        // 带行列的诊断渲染成「错误码 + 位置 + 源码行 + 下划线 + 建议」；其余错误保持一行。
        // 没有位置的错误不渲染源码，兜底文件名用不到。
        let diagnostics = diagnostics(".", &error);
        let count = diagnostics.len();
        for (index, (raw, diagnostic)) in diagnostics.iter().enumerate() {
            if index > 0 {
                eprintln!();
            }
            match render(diagnostic) {
                Some(text) => eprintln!("{text}"),
                None => eprintln!("zam: {}", zh::text(raw)),
            }
        }
        if count > 1 {
            eprintln!("\n{}", zh::error_count(count));
        }
        std::process::exit(1);
    }
}

/// 拆开一次失败里的多条诊断，按文件、行、列排序。
fn diagnostics(entry: &str, error: &str) -> Vec<(String, Diagnostic)> {
    let mut items: Vec<_> = error
        .split(compiler::DIAGNOSTIC_SEPARATOR)
        .map(|raw| (raw.to_owned(), diagnostic(entry, raw)))
        .collect();
    items.sort_by(|(_, a), (_, b)| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
    items
}

/// 终端里的显示宽度：制表符按 4 格，东亚宽字符与 emoji 按 2 格。
fn width(c: char) -> usize {
    match c {
        '\t' => 4,
        '\u{1100}'..='\u{115F}'
        | '\u{2E80}'..='\u{A4CF}'
        | '\u{AC00}'..='\u{D7A3}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF00}'..='\u{FF60}'
        | '\u{FFE0}'..='\u{FFE6}'
        | '\u{1F300}'..='\u{1FAFF}'
        | '\u{20000}'..='\u{3FFFD}' => 2,
        _ => 1,
    }
}

/// 源码行（制表符展开）和对应的下划线行。`column` 从 1 开始按字符计数；`token` 为真时只划
/// 出该位置的一个记号（词法/语法错误），否则划到语句所在行的末尾（语义错误指向语句起点）。
fn underline(line: &str, column: usize, token: bool) -> (String, String) {
    let chars: Vec<char> = line.chars().collect();
    let start = column.saturating_sub(1).min(chars.len());
    let end = if token {
        let mut end = start;
        match chars.get(start) {
            Some(c) if c.is_alphanumeric() || *c == '_' => {
                while chars
                    .get(end)
                    .is_some_and(|c| c.is_alphanumeric() || *c == '_')
                {
                    end += 1;
                }
            }
            Some('"') => {
                end += 1;
                while chars.get(end).is_some_and(|c| *c != '"') {
                    end += 1;
                }
                end = (end + 1).min(chars.len());
            }
            Some(_) => end += 1,
            None => {}
        }
        end
    } else {
        let mut end = chars.len();
        while end > start && (chars[end - 1].is_whitespace() || chars[end - 1] == '{') {
            end -= 1;
        }
        end
    };
    let shown = line.replace('\t', "    ");
    let pad: usize = chars[..start].iter().map(|c| width(*c)).sum();
    let span: usize = chars[start..end].iter().map(|c| width(*c)).sum();
    (
        shown,
        format!("{}{}", " ".repeat(pad), "^".repeat(span.max(1))),
    )
}

fn render(diagnostic: &Diagnostic) -> Option<String> {
    let (line, column) = (diagnostic.line?, diagnostic.column?);
    // 左侧栏按行号宽度对齐，`-->`、`|`、`=` 落在同一列。
    let gutter = " ".repeat(line.to_string().len());
    // 终端显示按语言翻译（见 zh.rs）；--json 的输出不经过这里，始终是英文。
    let colon = if zh::enabled() { "：" } else { ": " };
    let mut out = format!(
        "{}[{}]{colon}{}\n{gutter}--> {}:{line}:{column}",
        zh::word("error"),
        diagnostic.code,
        zh::text(&diagnostic.message),
        diagnostic.file
    );
    let source = std::fs::read_to_string(&diagnostic.file).ok();
    if let Some(text) = source
        .as_deref()
        .and_then(|text| text.lines().nth(line - 1))
    {
        let (shown, marks) = underline(text, column, diagnostic.category == "syntax");
        out.push_str(&format!(
            "\n{gutter} |\n{line} | {shown}\n{gutter} | {marks}"
        ));
    }
    if let Some(suggestion) = diagnostic.suggestion {
        out.push_str(&format!(
            "\n{gutter} = {}{colon}{}",
            zh::word("help"),
            zh::text(suggestion)
        ));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn underline_marks_tokens_or_statements_by_display_width() {
        // 记号：标识符、字符串字面量、单个符号；中文按 2 格对齐，制表符展开成 4 格。
        assert_eq!(
            underline("let 名字 = @x", 10, true),
            ("let 名字 = @x".into(), "           ^".into())
        );
        assert_eq!(
            underline("\tprintln(\"未闭合", 10, true),
            ("    println(\"未闭合".into(), "            ^^^^^^^".into())
        );
        assert_eq!(underline("x", 5, true).1, " ^");
        // 语句：划到行尾，去掉行尾空白与开块的 `{`。
        assert_eq!(
            underline("    while xs.len() > 0 {  ", 5, false).1,
            "    ^^^^^^^^^^^^^^^^^^"
        );
    }

    #[test]
    fn the_module_help_lists_every_standard_module() {
        for name in project::std_modules() {
            let words = STD_MODULES.split(|c: char| !c.is_ascii_alphanumeric());
            assert!(words.into_iter().any(|word| word == name), "{name}");
        }
    }

    #[test]
    fn diagnostic_categories_distinguish_repair_actions() {
        for (message, code) in [
            (
                "borrow escape: references cannot be stored in locals",
                "ZM422",
            ),
            ("borrow type mismatch for text", "ZM423"),
            ("cannot mutably borrow immutable value text", "ZM424"),
            ("expected explicit borrow of text", "ZM425"),
            ("borrow conflict: text", "ZM421"),
            ("string type mismatch", "ZM200"),
            ("unknown variable text", "ZM201"),
            ("entry: unknown function text", "ZM201"),
            ("unknown struct Point", "ZM201"),
            ("unknown type name Thing", "ZM201"),
            ("unknown field z", "ZM202"),
            (
                "main: ambiguous import for geometry.area",
                "ZM203",
            ),
            ("helpers.area requires use helpers", "ZM203"),
            ("missing or ambiguous struct import", "ZM203"),
            ("ambiguous string import", "ZM203"),
            ("duplicate function foo", "ZM204"),
            ("ui.Label._id is private to std/ui", "ZM205"),
            (
                "datetime.Date has private fields, so only std/datetime can build it; use datetime.date(...)",
                "ZM205",
            ),
            ("main: shapes.helper is private", "ZM205"),
            (
                "datetime.Date.year is read-only outside std/datetime; use datetime.date(...)",
                "ZM205",
            ),
            ("private method Point.bonus; declare it with pub fn", "ZM205"),
            (
                "private constant geo.SECRET; declare it with pub const",
                "ZM205",
            ),
            ("private struct", "ZM205"),
            (
                "json.to_json[datetime.Date]: datetime.Date has private fields, so it can't be written as JSON; store plain values instead, such as strings and numbers",
                "ZM205",
            ),
            ("reserved type name Thing", "ZM201"),
            ("println always ends the line, so it takes no end=", "ZM200"),
            ("print's sep= takes a string literal or a variable", "ZM200"),
            ("print's end= takes a string literal or a variable", "ZM200"),
            (
                "println got an unexpected keyword argument file; it takes only sep=",
                "ZM200",
            ),
            (
                "print got an unexpected keyword argument file; it takes only sep=, end= and flush=",
                "ZM200",
            ),
            (
                "max takes one list, then key= by name, such as max(xs, key=fn(x): x.age)",
                "ZM200",
            ),
            (
                "sort changes the list in place, so call it on a variable, such as xs.sort(key=fn(x): x.age); to sort the result of a call, use sorted(...)",
                "ZM200",
            ),
            (
                "sorted: key= must return a value with an order: i64, f64, bool, string, a tuple of these, or a struct that defines __lt__; this key returns Pos",
                "ZM200",
            ),
            (
                "sorted takes a list, a set, a dict or a string",
                "ZM200",
            ),
            ("cannot assign immutable value count", "ZM302"),
            ("unsupported type f64", "ZM900"),
            ("i64 literal overflow", "ZM600"),
            ("f64 literal is out of range", "ZM600"),
            (
                "type mismatch: + mixes i64 and f64; convert one side with f64(n) or i64(x)",
                "ZM200",
            ),
        ] {
            let d = diagnostic("entry.zm", message);
            assert_eq!(d.code, code, "{message}");
            // 报错自己写了改法的，不用再加一句。
            assert!(d.suggestion.is_some() || message.contains("; "), "{message}");
            assert_eq!(d.message, message);
        }
    }

    #[test]
    fn literal_overflow_suggests_a_smaller_literal() {
        let d = diagnostic("entry.zm", "i64 literal overflow");
        assert_eq!(d.code, "ZM600");
        assert_eq!(d.category, "arithmetic");
        assert_eq!(
            d.suggestion,
            Some("use a literal that fits in `i64` (max 9223372036854775807)")
        );
    }

    fn parse(entry: &str, error: &str) -> Diagnostic {
        diagnostic(entry, error)
    }

    #[test]
    fn diagnostics_parse_every_shape() {
        let with_file = parse(
            "entry.zm",
            r"C:\a\main.zm: line 3, column 9: unexpected character",
        );
        assert_eq!(with_file.file, r"C:\a\main.zm");
        assert_eq!((with_file.line, with_file.column), (Some(3), Some(9)));
        assert_eq!(with_file.function, None);
        assert_eq!(with_file.message, "unexpected character");
        assert_eq!(with_file.code, "ZM100");
        assert_eq!(with_file.category, "syntax");

        // 语义诊断由 project::check 传 <模块>:main 名字，消息里还可能出现别的冒号。
        let semantic = parse(
            "entry.zm",
            "line 6, column 5: main:main: fallible call main:f must be handled with ?",
        );
        assert_eq!(semantic.file, "entry.zm");
        assert_eq!(semantic.function.as_deref(), Some("main:main"));
        assert_eq!(
            semantic.message,
            "fallible call main:f must be handled with ?"
        );

        // 与位置无关的错误保留整段原文，位置为空。
        let plain = parse("entry.zm", "missing entry module main");
        assert_eq!(
            (plain.line, plain.column, plain.function),
            (None, None, None)
        );
        assert_eq!(plain.message, "missing entry module main");

        // 路径里的冒号不能当成 <模块>:<函数> 前缀。
        let config = parse("entry.zm", r"C:\p\zam.toml: missing string project.name");
        assert_eq!(config.file, "entry.zm");
        assert_eq!(config.function, None);
        assert_eq!(
            config.message,
            r"C:\p\zam.toml: missing string project.name"
        );
    }

    #[test]
    fn report_is_one_line_json() {
        let ok: project::Result<()> = Ok(());
        assert_eq!(
            report("build", "entry.zm", &ok),
            r#"{"command":"build","ok":true,"diagnostics":[]}"#
        );

        let failed: project::Result<()> =
            Err(r#"C:\a\main.zm: line 1, column 2: bad "quote""#.into());
        let line = report("check", "entry.zm", &failed);
        assert_eq!(line.lines().count(), 1);
        assert_eq!(
            line,
            r#"{"command":"check","ok":false,"diagnostics":[{"file":"C:\\a\\main.zm","line":1,"column":2,"function":null,"code":"ZM999","category":"general","message":"bad \"quote\"","suggestion":null}]}"#
        );
    }
}
