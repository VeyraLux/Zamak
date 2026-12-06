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
fn image_construction_pixels_crop_resize_and_flips() {
    let case = Case::new("image", "ops");
    let source = r##"use std/image

fn main() -> !string:
    let mut img = image.new(4, 3, r=10, g=20, b=30, a=200)?
    let p0 = img.get_pixel(0, 0)?
    println(f"{img.width}x{img.height} {p0.0},{p0.1},{p0.2},{p0.3}")

    img.set_pixel(1, 2, 250, 100, 50, a=180)?
    let p1 = img.get_pixel(1, 2)?
    println(f"{p1.0},{p1.1},{p1.2},{p1.3}")

    let fh = img.flip_horizontal()
    let p_fh = fh.get_pixel(2, 2)?
    println(f"fh={p_fh.0},{p_fh.1},{p_fh.2},{p_fh.3}")

    let fv = img.flip_vertical()
    let p_fv = fv.get_pixel(1, 0)?
    println(f"fv={p_fv.0},{p_fv.1},{p_fv.2},{p_fv.3}")

    let cropped = img.crop(1, 1, 2, 2)?
    let cp = cropped.get_pixel(0, 1)?
    println(f"crop={cropped.width}x{cropped.height} {cp.0},{cp.1},{cp.2},{cp.3}")

    # 2x2 纯梯度图双线性放大到 3x3。
    let mut g = image.new(2, 2, 0, 0, 0, 255)?
    g.set_pixel(1, 0, 200, 0, 0)?
    g.set_pixel(0, 1, 0, 200, 0)?
    g.set_pixel(1, 1, 200, 200, 0)?
    let up = g.resize(3, 3)?
    let mid = up.get_pixel(1, 1)?
    println(f"resize={up.width}x{up.height} {mid.0},{mid.1},{mid.2},{mid.3}")

    img.fill(1, 2, 3, a=4)?
    let pf = img.get_pixel(3, 2)?
    println(f"fill={pf.0},{pf.1},{pf.2},{pf.3}")

    let raw = image.from_rgba(1, 2, b"\x01\x02\x03\x04\x05\x06\x07\x08")?
    let rp = raw.get_pixel(0, 1)?
    println(f"raw={rp.0},{rp.1},{rp.2},{rp.3}")

    img.get_pixel(4, 0) catch e:
        println(e.contains("out of bounds"))
    image.from_rgba(2, 2, b"\x00\x01") catch e:
        println(e.contains("does not match"))
    img.crop(3, 1, 2, 2) catch e:
        println(e.contains("exceeds"))
"##;
    let output = case.run(source);
    assert_eq!(
        stdout(&output),
        "4x3 10,20,30,200\n250,100,50,180\nfh=250,100,50,180\nfv=250,100,50,180\ncrop=2x2 250,100,50,180\nresize=3x3 100,100,0,255\nfill=1,2,3,4\nraw=5,6,7,8\ntrue\ntrue\ntrue\n"
    );
}

#[test]
fn png_roundtrip_and_standard_decoders() {
    let case = Case::new("image", "png");
    let png_path = case
        .path("out.png")
        .display()
        .to_string()
        .replace('\\', "/");
    let source = format!(
        r##"use std/bytes
use std/image

fn main() -> !string:
    let mut img = image.new(9, 7, 0, 0, 0, 255)?

    for y in range(7):
        for x in range(9):
            img.set_pixel(x, y, x * 25, y * 35, (x + y) * 15, a=100 + x * 15)?

    let png_bytes = image.encode_png(&img)?
    let rt = image.decode(&png_bytes)?
    println(rt.width == 9 and rt.height == 7 and rt.pixels == img.pixels)

    img.save("{png_path}")?
    let loaded = image.load("{png_path}")?
    println(loaded.pixels == img.pixels)

    # Adam7 隔行扫描 RGBA (5x4)。
    let adam7_hex = "89504e470d0a1a0a0000000d49484452000000050000000408060000004633f5400000002b49444154789c6364606068306290ab3762906b84d12c0c6e72f50c0c728d0c0c081a24882200a2b1aa040049360de1268091b30000000049454e44ae426082"
    let adam7 = image.decode(&bytes.from_hex(adam7_hex)?)?
    let a1 = adam7.get_pixel(3, 2)?
    println(f"adam7={{adam7.width}}x{{adam7.height}} {{a1.0}},{{a1.1}},{{a1.2}},{{a1.3}}")

    # 调色板 + tRNS 透明色 (4x3)。
    let pal_hex = "89504e470d0a1a0a0000000d4948445200000004000000030803000000832a5ef400000300504c5445ff000000ff000000ff{zeros}14cf8b430000000174524e530040e6d8660000001449444154789c6360606462006146062606462600005f000d224dd57c0000000049454e44ae426082"
    let pal = image.decode_png(&bytes.from_hex(pal_hex)?)?
    let pp0 = pal.get_pixel(0, 0)?
    let pp1 = pal.get_pixel(1, 0)?
    let pp2 = pal.get_pixel(2, 0)?
    println(f"pal={{pp0.0}},{{pp0.3}} {{pp1.1}},{{pp1.3}} {{pp2.2}},{{pp2.3}}")

    # 1-bit 灰阶 (4x2)。
    let bit1_hex = "89504e470d0a1a0a0000000d494844520000000400000002010000000057d340ce0000000c49444154789c6358c0100000023400f11604b23f0000000049454e44ae426082"
    let bit1 = image.decode_png(&bytes.from_hex(bit1_hex)?)?
    let b0 = bit1.get_pixel(0, 0)?
    let b1 = bit1.get_pixel(1, 0)?
    println(f"bit1={{b0.0}} {{b1.0}}")

    # 损坏的 PNG CRC 应明确报错。
    let mut bad = copy(&png_bytes)
    bad[16] = bad[16] ^ 1
    image.decode_png(&bad) catch e:
        println(e.contains("CRC-32"))
"##,
        zeros = "0".repeat(1518)
    );
    let output = case.run(&source);
    assert_eq!(
        stdout(&output),
        "true\ntrue\nadam7=5x4 150,140,150,255\npal=255,0 255,255 255,255\nbit1=255 0\ntrue\n"
    );

    // CI runners have python3 but not Pillow. Always prove the IDAT stream
    // inflates with system zlib; only use Pillow when it is installed.
    let py = std::process::Command::new("python3")
        .args([
            "-c",
            r#"import sys, struct, zlib
p = sys.argv[1]
data = open(p, 'rb').read()
assert data[:8] == b'\x89PNG\r\n\x1a\n'
pos = 8
idat = b''
w = h = bit = color = None
while pos + 8 <= len(data):
    length = struct.unpack('>I', data[pos:pos+4])[0]
    typ = data[pos+4:pos+8]
    payload = data[pos+8:pos+8+length]
    if typ == b'IHDR':
        w, h, bit, color = struct.unpack('>IIBB', payload[:10])
    elif typ == b'IDAT':
        idat += payload
    elif typ == b'IEND':
        break
    pos += 12 + length
raw = zlib.decompress(idat)
assert w == 9 and h == 7 and bit == 8 and color == 6
assert len(raw) == 7 * (1 + 9 * 4)
print('zlib', w, h)
try:
    from PIL import Image
except ImportError:
    print('no-pillow')
else:
    im = Image.open(p)
    im.load()
    assert (im.size[0], im.size[1], im.mode) == (9, 7, 'RGBA')
    print('pillow', im.size[0], im.size[1], im.mode)
"#,
            &png_path,
        ])
        .output()
        .expect("python3 png check");
    assert!(
        py.status.success(),
        "system decoder rejected encode_png output: {}",
        String::from_utf8_lossy(&py.stderr)
    );
    let py_out = String::from_utf8_lossy(&py.stdout).replace("\r\n", "\n");
    assert!(
        py_out == "zlib 9 7\npillow 9 7 RGBA\n" || py_out == "zlib 9 7\nno-pillow\n",
        "unexpected decoder output: {py_out:?}"
    );
}

#[test]
fn jpeg_roundtrip_baseline_and_error_cases() {
    let case = Case::new("image", "jpeg");
    let jpg_path = case
        .path("out.jpg")
        .display()
        .to_string()
        .replace('\\', "/");
    let source = format!(
        r##"use std/bytes
use std/image

fn main() -> !string:
    let mut img = image.new(17, 13, 0, 0, 0, 255)?

    for y in range(13):
        for x in range(17):
            img.set_pixel(x, y, x * 15, y * 20, 128)?

    let jpg = image.encode_jpeg(&img, quality=92)?
    let rt = image.decode(&jpg)?
    println(f"rt={{rt.width}}x{{rt.height}}")
    let mut max_diff = 0

    for y in range(13):
        for x in range(17):
            let a = img.get_pixel(x, y)?
            let b = rt.get_pixel(x, y)?
            max_diff = max(max_diff, abs(a.0 - b.0))
            max_diff = max(max_diff, abs(a.1 - b.1))
            max_diff = max(max_diff, abs(a.2 - b.2))

    println(max_diff <= 12)

    img.save("{jpg_path}", quality=90)?
    let loaded = image.load("{jpg_path}")?
    println(loaded.width == 17 and loaded.height == 13)

    # 解码 Pillow 生成的 4:2:0 基线 JPEG (17x11，跨 MCU 边界)。
    let j420_hex = "ffd8ffe000104a46494600010100000100010000ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffdb00430103040405040509050509140d0b0d1414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414141414ffc0001108000b001103012200021101031101ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5100002010303020403050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffc4001f0100030101010101010101010000000000000102030405060708090a0bffc400b51100020102040403040705040400010277000102031104052131061241510761711322328108144291a1b1c109233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748494a535455565758595a636465666768696a737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9faffda000c03010002110311003f00f9f3c2dfb3ff00dcff0046ff00c76bd7fc2dfb3ffdcff46ffc76be87f0be8761f27fa2c75ebfe16d0ec3e4ff00458ff2af0737e35c5ebb9f17e1df8898ef7373e4ff00f867ff00fa76ff00c768afb97fb0ec3fe7d63fca8af86ff5db17e67f557fc443c7799fffd9"
    let j420 = image.decode_jpeg(&bytes.from_hex(j420_hex)?)?
    let p420 = j420.get_pixel(10, 6)?
    println(f"420={{j420.width}}x{{j420.height}} {{abs(p420.0 - 150) <= 12 and abs(p420.1 - 144) <= 12 and abs(p420.2 - 120) <= 12}}")

    # 解码灰度 JPEG (16x8)。
    let gray_hex = "ffd8ffe000104a46494600010100000100010000ffdb0043000302020302020303030304030304050805050404050a070706080c0a0c0c0b0a0b0b0d0e12100d0e110e0b0b1016101113141515150c0f171816141812141514ffc0000b080008001001011100ffc4001f0000010501010101010100000000000000000102030405060708090a0bffc400b5100002010303020403050504040000017d01020300041105122131410613516107227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9faffda0008010100003f00f9f3c2dfb3ff00dcff0046ff00c76bd7fc2dfb3ffdcff46ffc76bfffd9"
    let jgray = image.decode_jpeg(&bytes.from_hex(gray_hex)?)?
    let pg = jgray.get_pixel(8, 4)?
    println(f"gray={{jgray.width}}x{{jgray.height}} {{pg.0 == pg.1 and pg.1 == pg.2}}")

    # 渐进式 SOF2 应明确拒绝。
    let prog_hex = "ffd8ffe000104a46494600010100000100010000ffdb004300080606070605080707070909080a0c140d0c0b0b0c1912130f141d1a1f1e1d1a1c1c20242e2720222c231c1c2837292c30313434341f27393d38323c2e333432ffdb0043010909090c0b0c180d0d1832211c213232323232323232323232323232323232323232323232323232323232323232323232323232323232323232323232323232ffc2001108000b001103012200021101031101ffc400160001010100000000000000000000000000050006ffc400160101010100000000000000000000000000040305ffda000c0301000210031000000119265291b3d6ae2ee7ffc400191000030101010000000000000000000000000102041214ffda00080101000105028ca4653ca44a2251ca3fffc40017110003010000000000000000000000000000020414ffda0008010301013f0182f737b9ffc4001811000203000000000000000000000000000002030414ffda0008010201013f0196e31b18ffc4001510010100000000000000000000000000000031ffda0008010100063f02888888ffc40017100101010100000000000000000000000000511061ffda0008010100013f21dda8494e27ffda000c03010002000300000010f7ff00ffc4001511010100000000000000000000000000001021ffda0008010301013f10803fffc40014110100000000000000000000000000000010ffda0008010201013f100bffc4001a10000105010000000000000000000000000010112131c1f0ffda0008010100013f10a705383a623042423fffd9"
    image.decode_jpeg(&bytes.from_hex(prog_hex)?) catch e:
        println(e.contains("progressive"))

    image.encode_jpeg(&img, quality=0) catch e:
        println(e.contains("quality"))
"##
    );
    let output = case.run(&source);
    assert_eq!(
        stdout(&output),
        "rt=17x13\ntrue\ntrue\n420=17x11 true\ngray=16x8 true\ntrue\ntrue\n"
    );
}
