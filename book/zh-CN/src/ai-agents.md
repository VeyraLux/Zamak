# 配合 AI 编程助手

Zamak 在设计时就考虑到它既由人来写，也由 AI 编程助手来写。AI 助手能在命令行里查语言的写法，诊断信息稳定且便于机器读取，`zam` 还能把项目配置好，让你的 AI 助手知道从哪里开始。

## 为 AI 助手创建项目

```sh
zam new myapp --template ai
```

除了常规的 `zam.toml` 和 `src/main.zm`，这条命令还会生成：

| 文件 | 由谁读取 |
| --- | --- |
| `.claude/skills/zamak/SKILL.md` | Claude Code，任务涉及 Zamak 时把它作为 Skill 载入。 |
| `AGENTS.md` | Codex、Cursor 等会读取 `AGENTS.md` 的 AI 助手。 |
| `.mcp.json` | 支持 MCP 的 AI 助手，按它启动 `zam mcp`。 |
| `README.md` | 人，里面有构建和运行项目的命令。 |

`SKILL.md` 和 `AGENTS.md` 都不到 2 KB，因为 AI 助手每次对话都要读它们。里面写了怎么查语言的写法、怎么检查改动，以及有哪些命令和 MCP 工具。

## 查写法

`zam docs` 打印一张约 6 KB 的核心页：每个程序都用得到的写法，加一份主题列表。其余内容要用时再问，用不到就不占 AI 助手的上下文：

```sh
zam docs                 # 核心页
zam docs sqlite          # 一个主题或模块
zam docs json.loads      # 一个函数的签名
zam docs "read a file"   # 一个问题
zam docs lambda          # Python 里有、Zamak 写法不同的词
zam docs ZM301           # 一个错误码
```

一次回答最多 7 KB，多数在 2 KB 左右。手册编在 `zam` 里，和你装的版本一致；内容是英文的。里面的每个例子都在 Zamak 自己的测试里编译过，写出的输出也核对过。

## 工作循环

这些文件让 AI 助手小步推进，每一步都经过检查：

1. 用 `zam docs` 读核心页，再查任务要用到的内容。
2. 改一处，运行 `zam check --json .`，修好它报告的错误。
3. 检查通过后，运行 `zam run .` 和 `zam test .`。
4. 收尾前运行 `zam fmt .`。

这个循环很适合 AI 助手：`zam check` 不到一秒就能完成，也不需要 C 编译器；每条诊断都准确说明要改什么：

```json
{"file":"main.zm","line":5,"column":5,"function":"main:main","code":"ZM301","category":"ownership","message":"use after move: names","suggestion":"to use a value again, write copy(x) where it was moved, or take it as a borrow, such as fn show(xs: &[i64])"}
```

- `code` 标识错误的种类，含义永远不变。
- `category` 对错误码分组，例如 `syntax`、`type`、`ownership`。
- `suggestion` 是具体的修改建议；代码用了 Python 写法时，它常常直接给出 Zamak 的写法。

## 为什么 AI 写得好 Zamak

- **读手册就够**：2026 年 10 月的一项测试里，三个从没见过 Zamak 的模型读了它的手册，完成了全部 24 个任务，其中 19 个一次通过。同样的任务，用 Rust 一次通过 23 个，用 Go 是 24 个。方法和数据在仓库的 [bench/ai/live](https://github.com/VeyraLux/Zamak/tree/main/bench/ai/live) 里。手册拆成按主题查之后，这项测试还没有重跑。
- **熟悉的语法**：AI 读过大量 Python，Zamak 尽可能沿用 Python 的名字和规则。
- **错误发现得早**：类型和所有权错误在 `zam check` 阶段就出现，而不是等到运行时；整数溢出和下标越界会带着清楚的消息停下，不会产生 AI 可能察觉不到的错误结果。
- **按函数报告错误**：`zam` 每个函数报告一次类型错误，所以 AI 一次编辑就能修好好几处。

## 在已有项目里加入 Zamak 说明

要在已有项目里给 AI 助手提供 Zamak 的说明，可以用 `--template ai` 创建一个临时项目，再把 `AGENTS.md`、`.claude/skills/zamak/` 或 `.mcp.json` 复制到你的项目里。

## 用 MCP 连接 AI 助手

`zam mcp` 运行一个模型上下文协议（MCP）服务器，支持 MCP 的 AI 助手可以直接调用 Zamak，不必在终端里敲命令。用 `--template ai` 创建的项目自带启动它的 `.mcp.json`：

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

Claude Code 和 Cursor 打开项目时会读取 `.mcp.json`。其他 AI 助手可以在它的 MCP 设置里添加一个服务器，命令填 `zam`，参数填 `mcp`。服务器提供这些工具：

| 工具 | 作用 |
| --- | --- |
| `docs` | 像 `zam docs` 一样回答 `query`：一个主题、一个名字、一个错误码或一个问题。不给就返回核心页。 |
| `check` | 检查程序，返回错误和它们的错误码、位置、改法。 |
| `run` | 构建并运行程序，可以传参数和标准输入，返回程序的输出和退出码。运行超过 60 秒的程序会被停掉。 |
| `test` | 运行测试，可以只运行名字里包含某个词的测试。 |
| `format` | 像 `zam fmt` 一样格式化项目文件。 |
| `build` | 构建项目，返回诊断信息和可执行文件的路径。 |
| `hover` | 给出文件、行、列（从 1 数起），返回那里的类型或签名。 |

`check`、`run`、`test`、`format` 接受 `path`，也接受 `code`。给 `code` 时，AI 助手不用建文件就能试几行代码：

```json
{"name": "run", "arguments": {"code": "fn main(): print(sorted([3, 1, 2]))"}}
```

这些工具调用的就是 `zam` 本身，所以结果和命令行一致。为了少占上下文，它们最多返回 20 条错误和 16 KB 输出，并说明省略了多少。

服务器还提供[资源](https://modelcontextprotocol.io/docs/concepts/resources)：MCP 客户端可以把它们装进助手的上下文。

| 资源 | 内容 |
| --- | --- |
| `zamak://reference` | `zam docs` 的核心页。 |
| `zamak://docs/{topic}` | 一个主题，例如 `zamak://docs/sqlite`。 |
| `zamak://diagnostics` | 每个错误码的分类与含义。 |

内容和 `docs` 工具返回的是同一段文字。

## 小结

- `zam new NAME --template ai` 为 Claude Code 配好 `SKILL.md`，为其他 AI 助手配好 `AGENTS.md`。
- `zam docs` 先给 AI 助手一张核心页，其余的有问才答。
- AI 助手按 `zam check --json`、小改一处、运行的循环工作。
- `zam mcp` 把同样的工具直接交给支持 MCP 的 AI 助手，还能不建文件就运行一段代码。
- 稳定的错误码、分类和修改建议，让 AI 助手很容易照着诊断去修改。
