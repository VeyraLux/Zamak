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
fn zlib_checksums_and_python_vectors() {
    let case = Case::new("zlib", "vectors");
    let source = r##"use std/zlib
use std/bytes

fn main() -> !string:
    println(zlib.crc32(b""))
    println(zlib.crc32(b"123456789"))
    println(zlib.adler32(b""))
    println(zlib.adler32(b"Wikipedia"))

    let dyn_zlib = bytes.from_hex("78dacb48cdc9c957c84022cbf38b7252145184868004007e984829")?
    let dec1 = zlib.decompress(&dyn_zlib)?
    println(f"{len(dec1)}:{dec1.decode()?[:25]}")

    let raw_dyn = bytes.from_hex("cb48cdc9c957c84022cbf38b725214518486800400")?
    let dec2 = zlib.inflate(&raw_dyn)?
    println(dec1 == dec2)

    let raw_fix = bytes.from_hex("4b4c4a4e444200")?
    println(zlib.inflate(&raw_fix)?.decode()?)

    let gz_fname = bytes.from_hex("1f8b080840e2010002ff68692e74787400cb48cdc9c957c84022cbf38b72521451848680040074ce8094c8000000")?
    println(zlib.gzip_decompress(&gz_fname)? == dec1)

    let btype2 = bytes.from_hex("789c55545bb684200cdb9222c36339fde80eb2ff73d3177a9d1115689ba6a1105d6a17780b3862dcc0901153bcc5e61b9f53b5d91454ae32f9c5c387db86894583451be1ac88b9d588d07aee1568031fda7d21d7f5ddeb9ee95aee33459b5f06e78723f5a5a7b06f24943241a2f7f79f9e552013637471049d9bb641ca9c5f4b4f225c8afabb7f9915f614cb3890e8b254cd5dd281edc6894f34fe8285b45881f8360f62cc06d57acf9791dd0e6ae1cbb4ad48148831508d9a8c68a407eef51102e04447c7b4a5a675d9d628a30191d9c385a1b8e64ccae9e216071830065387031918fe5d9c7ec97a590bdc88f475e3536b61ea4d3ff9e9c7c89c8b73b23554654e3e02a1c26cad43b25abd805ca5837ec4d482736954dc3a003673c0ccb0bf808dc8e92e2c83d4aeace29b295e8819c17e3f0d7b429a2797dbf6eccafa4a0f248205492108cba576c086af2377e01f837e681c9ce41930c3872ff33ad866b107432ca565759945a9760a46921e6914ea93291903037e8c399b40d35f4a3f2b59d82c087dc7fa8af9c7b70617579db9d754239cabbdb367e449136b0e75327dec6163b5653369a3025e470305621de1392ba77315e4242c65d9bce3bd1914ca11e934fdb4a57002ef10337189a9a64006c4f8dad52abc5ef3a35762c293256a97477aebdb8a0d39c72c7210549e6c4ee90ca81eb48a1d3cd5eb4a00b9f20744053f28")?
    let dec_btype2 = zlib.decompress(&btype2)?
    println(f"{len(dec_btype2)}:{zlib.adler32(&dec_btype2)}")
"##;
    let output = case.run(source);
    assert_eq!(
        stdout(&output),
        "0\n3421780262\n1\n300286872\n200:hello hello hello world! \ntrue\nabcabcabcabcabc\ntrue\n1500:1141194536\n"
    );
}

#[test]
fn zlib_roundtrips_and_error_cases() {
    let case = Case::new("zlib", "roundtrip");
    let source = r##"use std/zlib

fn main() -> !string:
    let empty = b""
    for lvl in [0, 1, 6, 9]:
        let z = zlib.compress(&empty, lvl)?
        let r = zlib.decompress(&z)?
        if len(r) != 0:
            fail "empty roundtrip failed"
    println("empty ok")

    let mut rep: bytes = []
    for _ in range(10000):
        rep.push(65)
    for lvl in [0, 1, 6, 9]:
        let z = zlib.compress(&rep, lvl)?
        let r = zlib.decompress(&z)?
        if r != rep:
            fail "rep roundtrip failed"
        if lvl > 0 and len(z) >= 200:
            fail f"expected compact compression at level {lvl}, got {len(z)}"
    println("rep ok")

    let mut mix: bytes = []
    let mut seed = 1337
    for i in range(4000):
        seed = (seed * 1103515245 + 12345) & 0x7fffffff
        if (i & 3) == 0:
            mix.push((seed >> 16) & 0xff)
        else:
            mix.push(97 + (i % 7))
    let z_mix = zlib.compress(&mix, 6)?
    let g_mix = zlib.gzip_compress(&mix)?
    let d_mix = zlib.deflate(&mix, 9)?
    println(zlib.decompress(&z_mix)? == mix)
    println(zlib.gzip_decompress(&g_mix)? == mix)
    println(zlib.inflate(&d_mix)? == mix)

    # 不可压缩随机数据应回退为 stored 块而不大幅膨胀。
    let mut rand: bytes = []
    let mut s = 42
    for _ in range(1500):
        s = (s * 1664525 + 1013904223) & 0xffffffff
        rand.push((s >> 24) & 0xff)
    let z_rand = zlib.compress(&rand, 6)?
    println(len(z_rand) <= len(rand) + 20)
    println(zlib.decompress(&z_rand)? == rand)

    # 大于 65535 字节的 stored 多块往返。
    let mut big: bytes = []
    for i in range(70000):
        big.push(i & 0xff)
    let z0 = zlib.compress(&big, 0)?
    let z6 = zlib.compress(&big, 6)?
    println(zlib.decompress(&z0)? == big)
    println(zlib.decompress(&z6)? == big)

    # 错误用例检查（\x09\x1c：不支持的压缩方法 9；\x06：reserved btype=3）。
    let bad_hdr = b"\x09\x1c\x03\x00\x00\x00\x00\x01"
    zlib.decompress(&bad_hdr) catch e:
        println(e.contains("method"))

    let mut bad_sum = copy(&z_mix)
    bad_sum[len(bad_sum) - 1] = bad_sum[len(bad_sum) - 1] ^ 1
    zlib.decompress(&bad_sum) catch e:
        println(e.contains("Adler-32"))

    let mut bad_gz = copy(&g_mix)
    bad_gz[len(bad_gz) - 6] = bad_gz[len(bad_gz) - 6] ^ 1
    zlib.gzip_decompress(&bad_gz) catch e:
        println(e.contains("CRC-32"))

    zlib.compress(&empty, 10) catch e:
        println(e.contains("level"))

    zlib.inflate(b"\x06") catch e:
        println(e.contains("reserved"))
"##;
    let output = case.run(source);
    assert_eq!(
        stdout(&output),
        "empty ok\nrep ok\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\ntrue\n"
    );
}

#[test]
fn zlib_system_inflate_accepts_dynamic_huffman() {
    // Regression for incomplete lit/len Huffman tables after max-bits clipping (#35).
    // Builds PNG-filter-like RGBA rows that skew symbol frequencies, compresses with
    // Zamak, then checks the bytes with Python's system zlib (not Zamak decompress).
    let case = Case::new("zlib", "system-inflate");
    let out_path = case
        .path("packed.zlib")
        .display()
        .to_string()
        .replace('\\', "/");
    let source = format!(
        r##"use std/zlib
use std/fs

fn main() -> !string:
    # 模拟 PNG 逐行过滤后的原始字节：每行滤镜字节 + RGBA，频率偏斜到会触发码长裁剪。
    let width = 320
    let height = 180
    let mut raw: bytes = []

    for y in range(height):
        raw.push(0)
        for x in range(width):
            let v = (x * 13 + y * 7) & 0xff
            raw.push(v)
            raw.push((v * 3 + 11) & 0xff)
            raw.push((255 - v) & 0xff)
            raw.push(200 + (x & 31))

        if (y & 15) == 0:
            for _ in range(64):
                raw.push(0)
            raw.push(1)
            raw.push(2)
            raw.push(255)

    let packed = zlib.compress(&raw, 6)?
    fs.write_bytes("{out}", &packed)?
    let back = zlib.decompress(&packed)?
    if back != raw:
        fail "zamak roundtrip mismatch"
    println(f"{{len(raw)}}:{{len(packed)}}")
"##,
        out = out_path
    );
    let output = case.run(&source);
    let stdout_text = stdout(&output);
    let parts: Vec<&str> = stdout_text.trim().split(':').collect();
    assert_eq!(parts.len(), 2, "stdout={stdout_text}");
    let raw_len: usize = parts[0].parse().unwrap();
    let packed_len: usize = parts[1].parse().unwrap();
    assert!(raw_len > 100_000, "raw_len={raw_len}");
    assert!(packed_len > 0 && packed_len < raw_len);

    let packed = std::fs::read(case.path("packed.zlib")).unwrap();
    assert_eq!(packed.len(), packed_len);
    let py = std::process::Command::new("python3")
        .args([
            "-c",
            "import sys,zlib; d=open(sys.argv[1],'rb').read(); u=zlib.decompress(d); print(len(u))",
            case.path("packed.zlib").to_str().unwrap(),
        ])
        .output()
        .expect("python3 zlib check");
    assert!(
        py.status.success(),
        "system zlib rejected stream: {}",
        String::from_utf8_lossy(&py.stderr)
    );
    let py_out = String::from_utf8_lossy(&py.stdout).trim().to_string();
    assert_eq!(py_out, raw_len.to_string());
}

#[test]
fn zlib_build_huff_rejects_incomplete_lengths() {
    // Unit-level coverage lives in compress output + system zlib above.
    // Here: a dynamic block whose code-length alphabet is incomplete must fail decode.
    let case = Case::new("zlib", "incomplete-cl");
    let source = r##"use std/zlib
use std/bytes

fn main() -> !string:
    # 最小不完整动态块：HLIT/HDIST/HCLEN 后只给一个码长 1，Kraft 不满。
    # 78 9c | 最终块 + btype=2 | hlit=0 hdist=0 hclen=0 -> 4 个 CL 码，全 0 非法/不完整。
    zlib.decompress(&bytes.from_hex("789c0400000000ffff")?) catch e:
        println(len(e) > 0)
"##;
    let output = case.run(source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output).trim(), "true");
}
