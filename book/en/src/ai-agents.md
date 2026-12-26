# Work with AI coding agents

Zamak is designed to be written by AI coding agents as well as by people. Your agent can look up the language from the command line, the diagnostics are stable and machine-readable, and `zam` can set up a project so that your agent knows where to start.

## Start a project for your agent

```sh
zam new myapp --template ai
```

Besides the usual `zam.toml` and `src/main.zm`, this creates:

| File | Read by |
| --- | --- |
| `.claude/skills/zamak/SKILL.md` | Claude Code, which loads it as a skill whenever the task involves Zamak. |
| `AGENTS.md` | Codex, Cursor, and other agents that read `AGENTS.md`. |
| `.mcp.json` | Agents that support MCP, which start `zam mcp` from it. |
| `README.md` | People, with the commands to build and run the project. |

`SKILL.md` and `AGENTS.md` are under 2 KB each, because your agent reads them in every conversation. They say how to look up the language, how to check a change, and which commands and MCP tools there are.

## Look things up

`zam docs` prints a core page of about 6 KB: what every program needs, and a list of topics. The rest is one question away, so it takes up your agent's context only when it's needed:

```sh
zam docs                 # the core page
zam docs sqlite          # a topic or a module
zam docs json.loads      # the signature of a function
zam docs "read a file"   # a question
zam docs lambda          # a word from Python that Zamak writes another way
zam docs ZM301           # an error code
```

An answer is at most 7 KB, and most are about 2 KB. The reference is built into `zam`, so it matches the version you have. Every example in it is compiled in Zamak's own tests, and the output it shows is checked.

## The working loop

The files tell the agent to work in small, checked steps:

1. Read the core page with `zam docs`, and look up what the task needs.
2. Make a change, run `zam check --json .`, and fix what it reports.
3. When the check passes, run `zam run .` and `zam test .`.
4. Run `zam fmt .` before finishing.

This loop suits agents because `zam check` takes a fraction of a second and needs no C compiler, and because each diagnostic says exactly what to change:

```json
{"file":"main.zm","line":5,"column":5,"function":"main:main","code":"ZM301","category":"ownership","message":"use after move: names","suggestion":"to use a value again, write copy(x) where it was moved, or take it as a borrow, such as fn show(xs: &[i64])"}
```

- `code` identifies the kind of error and never changes meaning.
- `category` groups codes, such as `syntax`, `type`, or `ownership`.
- `suggestion` is a concrete fix, often naming the Zamak spelling when the code used a Python one.

## Why agents write Zamak well

- **The reference is enough.** In a benchmark in October 2026, three models that had never seen Zamak read its reference and solved all 24 tasks, 19 of them on the first try. In Rust they got 23 on the first try, and in Go 24. The method and data are in the repository under [bench/ai/live](https://github.com/VeyraLux/Zamak/tree/main/bench/ai/live). The benchmark hasn't been run again since the reference was split into topics.
- **Familiar syntax.** Agents have read a lot of Python, and Zamak keeps Python's names and rules wherever it can.
- **Mistakes surface early.** Type and ownership errors appear in `zam check`, not at run time, and integer overflow and out-of-bounds indexes stop with a clear message instead of producing wrong results that an agent might not notice.
- **Errors per function.** Because `zam` reports type errors once per function, an agent can fix several of them in one edit.

## Add Zamak to an existing project

To give an agent Zamak instructions in a project that already exists, create a throwaway project with `--template ai` and copy `AGENTS.md`, `.claude/skills/zamak/`, or `.mcp.json` into your project.

## Connect your agent with MCP

`zam mcp` runs a Model Context Protocol (MCP) server, so agents that support MCP can call Zamak directly instead of running commands in a shell. Projects made with `--template ai` include a `.mcp.json` that starts it:

```json
{
  "mcpServers": {
    "zamak": {
      "command": "zam",
      "args": ["mcp"]
    }
  }
}
```

Claude Code and Cursor pick up `.mcp.json` when you open the project. For another agent, add a server with the command `zam` and the argument `mcp` in its MCP settings. The server offers these tools:

| Tool | What it does |
| --- | --- |
| `docs` | Answers a `query`, like `zam docs`: a topic, a name, an error code, or a question. Without one, it returns the core page. |
| `check` | Checks the program and returns the errors with their codes, positions, and fixes. |
| `run` | Builds and runs the program, with optional arguments and standard input, and returns its output and exit code. A program that runs longer than 60 seconds is stopped. |
| `test` | Runs the tests, optionally only those whose names contain a word. |
| `format` | Formats the project's files, like `zam fmt`. |
| `build` | Builds the project and returns the diagnostics and the path of the executable. |
| `hover` | Given a file, line, and column (counted from 1), returns the type of the name there or its signature. |

`check`, `run`, `test`, and `format` take either a `path` or a `code`. With `code`, your agent can try a few lines without creating a file:

```json
{"name": "run", "arguments": {"code": "fn main(): print(sorted([3, 1, 2]))"}}
```

The tools run `zam` itself, so they agree with the command line. To save context, they return at most 20 errors and 16 KB of output, and say how much they left out.

The server also publishes [resources](https://modelcontextprotocol.io/docs/concepts/resources), which an MCP client can load into the agent's context:

| Resource | What it holds |
| --- | --- |
| `zamak://reference` | The core page of `zam docs`. |
| `zamak://docs/{topic}` | One topic, such as `zamak://docs/sqlite`. |
| `zamak://diagnostics` | Every diagnostic code with its category and meaning. |

They hold the same text that the `docs` tool returns.

## Summary

- `zam new NAME --template ai` sets up `SKILL.md` for Claude Code and `AGENTS.md` for other agents.
- `zam docs` gives your agent a core page, and answers its questions one at a time.
- Agents work in a loop of `zam check --json`, a small fix, and a run.
- `zam mcp` gives MCP agents the same tools directly, and runs a piece of code without a file.
- Stable codes, categories, and suggestions make diagnostics easy for agents to act on.
