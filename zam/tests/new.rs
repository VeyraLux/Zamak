use std::{fs, process::Command};

fn zam(args: &[&str]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_zam"));
    command.args(args);
    command.env("ZAMAK_LANG", "en");
    command.output().unwrap()
}

#[test]
fn new_scaffolds_a_runnable_project_and_refuses_existing() {
    let root = std::env::temp_dir().join(format!("zam-new-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let project = root.join("hello");
    let project = project.to_str().unwrap();

    let output = zam(&["new", project]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(output.stdout.is_empty(), "stdout 只留给程序输出");
    assert!(stderr.contains("NEW "), "{stderr}");
    assert_eq!(
        fs::read_to_string(root.join("hello/zam.toml")).unwrap(),
        "[project]\nname = \"hello\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("hello/src/main.zm")).unwrap(),
        "fn main():\n    println(\"hello from zamak\")\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("hello/.gitignore")).unwrap(),
        "build/\n"
    );

    // 骨架能直接检查，而且本来就是格式化过的。
    assert!(zam(&["check", project]).status.success());
    let formatted = zam(&["fmt", project]);
    assert!(formatted.status.success());
    assert!(!String::from_utf8_lossy(&formatted.stderr).contains("FORMAT"));

    // 目录已存在就拒绝，绝不覆盖里面的文件。
    fs::write(root.join("hello/src/main.zm"), "fn main(): pass\n").unwrap();
    let again = zam(&["new", project]);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("already exists"));
    assert_eq!(
        fs::read_to_string(root.join("hello/src/main.zm")).unwrap(),
        "fn main(): pass\n"
    );

    // 项目名必须是标识符（zam.toml 的 name 会写进配置）。
    let bad = root.join("my-app");
    let rejected = zam(&["new", bad.to_str().unwrap()]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("identifier"));
    assert!(!bad.exists());

    let ai = root.join("ai");
    let output = zam(&["new", ai.to_str().unwrap(), "--template", "ai"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(output.stdout.is_empty());
    // Claude Code 的 Skill 与其他助手读的 AGENTS.md：内容相同，写怎么查手册和怎么检查。
    // 每次对话都要读它，所以手册本身不抄进来。
    let skill = std::fs::read_to_string(ai.join(".claude/skills/zamak/SKILL.md")).unwrap();
    assert!(
        skill.starts_with("---\nname: zamak\ndescription: "),
        "{skill}"
    );
    let agents = std::fs::read_to_string(ai.join("AGENTS.md")).unwrap();
    assert!(agents.contains("zam check --json ."));
    assert!(agents.contains("Run `zam docs`"), "{agents}");
    assert!(agents.len() < 2500, "AGENTS.md is {} bytes", agents.len());
    assert!(skill.ends_with(&agents));
    assert!(ai.join("README.md").exists());
    let mcp = std::fs::read_to_string(ai.join(".mcp.json")).unwrap();
    assert!(mcp.contains("\"args\": [\"mcp\"]"), "{mcp}");
    assert!(zam(&["check", "--json", ai.to_str().unwrap()])
        .status
        .success());
    let run = zam(&["run", ai.to_str().unwrap()]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), "hello from zamak\n");
    let formatted = zam(&["fmt", ai.to_str().unwrap()]);
    assert!(formatted.status.success());
    assert!(!String::from_utf8_lossy(&formatted.stderr).contains("FORMAT"));

    fs::remove_dir_all(&root).unwrap();
}
