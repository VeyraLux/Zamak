mod common;

use common::Case;

fn stdout(output: &std::process::Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn csv_parses_formats_dicts_and_files_per_rfc4180() {
    let case = Case::new("csv", "rfc4180");
    let file_path = case
        .path("people.csv")
        .display()
        .to_string()
        .replace('\\', "/");
    let source = format!(
        r##"use std/csv

fn main() -> !string:
    let text = "\ufeffname,note,score\r\nAda,\"hello, \"\"world\"\"\",95\r\n\"Bob\nJr.\",\"line1\nline2\",88\r\nCara,,\n"
    let rows = csv.parse(&text)?
    println(len(rows))
    println(rows[1][0])
    println(rows[1][1])
    println(rows[2][0])
    println(rows[2][1])
    let r3 = &rows[3]
    let empty_tail = r3[1] == "" and r3[2] == ""
    println(f"empty_tail={{empty_tail}}")

    let dicts = csv.parse_dicts(&text)?
    let d0 = &dicts[0]
    let d0_name = copy(&d0["name"])
    let d0_note = copy(&d0["note"])
    println(f"{{len(dicts)}} {{d0_name}}={{d0_note}}")

    let formatted = csv.format(&rows)?
    let rt = csv.parse(&formatted)?
    println(rt == rows)

    let out_dicts = csv.format_dicts(&dicts, ["score", "name"])?
    println(out_dicts)

    let tsv = csv.parse("a\tb\n1\t\"x\ty\"\n", delimiter="\t")?
    println(f"{{tsv[1][0]}}|{{tsv[1][1]}}")

    csv.write("{file_path}", &rows)?
    let from_disk = csv.read("{file_path}")?
    println(from_disk == rows)
    let disk_dicts = csv.read_dicts("{file_path}")?
    println(disk_dicts[2]["name"])

    # 空输入与 EOF 末尾逗号。
    println(len(csv.parse("")?))
    let eof_comma = csv.parse("x,")?
    let tail_empty = eof_comma[0][1] == ""
    println(f"{{eof_comma[0].len()}}:{{tail_empty}}")

    # 错误检查。
    csv.parse("\"unclosed") catch e:
        println(e.contains("unterminated"))
    csv.parse("\"a\"bad,b") catch e:
        println(e.contains("closing quote"))
    csv.parse("a\"b,c") catch e:
        println(e.contains("unquoted"))
    csv.parse("a,b", delimiter="::") catch e:
        println(e.contains("delimiter"))
    csv.parse_dicts("a,b\n1\n") catch e:
        println(e.contains("column"))
"##
    );
    let output = case.run(&source);
    assert_eq!(
        stdout(&output),
        "4\nAda\nhello, \"world\"\nBob\nJr.\nline1\nline2\nempty_tail=true\n3 Ada=hello, \"world\"\ntrue\nscore,name\n95,Ada\n88,\"Bob\nJr.\"\n,Cara\n\n1|x\ty\ntrue\nCara\n0\n2:true\ntrue\ntrue\ntrue\ntrue\ntrue\n"
    );
}
