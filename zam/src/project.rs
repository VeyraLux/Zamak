use crate::compiler::{self, Block, Expr, Instruction, Module};
use crate::native;
use crate::package;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

pub type Result<T> = std::result::Result<T, String>;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);
const VERSION: &str = concat!("zam-", env!("CARGO_PKG_VERSION"), "-native-c-123");

pub fn hash(parts: &[&[u8]]) -> String {
    let mut digest = Sha256::new();
    for part in parts {
        digest.update((part.len() as u64).to_le_bytes());
        digest.update(part);
    }
    digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn cache_dir() -> PathBuf {
    env::var_os("ZAMAK_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(
                env::var_os("USERPROFILE")
                    .or_else(|| env::var_os("HOME"))
                    .unwrap_or_else(|| ".".into()),
            )
            .join(".zam/cache")
        })
}

fn atomic_write_if_absent(path: &Path, bytes: &[u8]) -> Result<bool> {
    let parent = path.parent().ok_or("output has no parent directory")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = parent.join(format!(
        ".zam-{}-{}.tmp",
        std::process::id(),
        TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        match fs::hard_link(&temp, path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e.to_string()),
        }
    })();
    let cleanup = fs::remove_file(&temp);
    if result.is_ok() && temp.exists() {
        cleanup.map_err(|e| e.to_string())?;
    }
    result
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    if atomic_write_if_absent(path, bytes)? {
        return Ok(());
    }
    let existing = fs::read(path).map_err(|e| e.to_string())?;
    if existing == bytes {
        Ok(())
    } else {
        Err(format!("corrupt cache entry {}", path.display()))
    }
}

struct Input {
    source: String,
    module: Module,
    // `zam fmt` 要落盘；模块 id 与文件名不一定同名（单文件入口恒为 main）。
    path: PathBuf,
    // 来自哪个依赖包；项目自己的模块是 None。
    package: Option<String>,
}

pub struct Project {
    pub name: String,
    pub root: PathBuf,
    entry: String,
    // 直接检查单个 .zm 文件（不是项目）：报错里只有一个模块，函数名前的 `main:` 前缀是多余的。
    single: bool,
    modules: BTreeMap<String, Input>,
    // 项目与各个依赖包的 `[native]`：（包的根目录, 设置）。
    native: Vec<(PathBuf, package::Native)>,
    // `[app]` 与命令行的 `--noconsole`、`--icon`；图标路径已经是完整路径。
    app: package::App,
    // 库：`zam.toml` 没写 entry，没有 main，只能检查和测试。`entry` 是它的第一个模块，测试的
    // 入口生成在那里。
    pub library: bool,
    pub version: Option<crate::registry::Version>,
    pub description: Option<String>,
}

/// 编辑器里还没保存的内容（`zam lsp`）：规范化路径 → 文本。加载项目时优先读这里，
/// 所以边打字边检查不用先存盘。命令行用不到它，始终为空。
static OVERLAY: std::sync::RwLock<BTreeMap<PathBuf, String>> =
    std::sync::RwLock::new(BTreeMap::new());

fn overlay_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// 设置或清除（`None`）某个文件的未保存内容。
pub fn set_overlay(path: &Path, text: Option<String>) {
    let mut overlay = OVERLAY.write().unwrap();
    match text {
        Some(text) => overlay.insert(overlay_key(path), text),
        None => overlay.remove(&overlay_key(path)),
    };
}

/// 某个文件的未保存内容（没有就是 None）。
pub fn read_overlay(path: &Path) -> Option<String> {
    OVERLAY.read().unwrap().get(&overlay_key(path)).cloned()
}

fn read_source(path: &Path) -> std::io::Result<String> {
    {
        let overlay = OVERLAY.read().unwrap();
        if !overlay.is_empty() {
            if let Some(text) = overlay.get(&overlay_key(path)) {
                return Ok(text.clone());
            }
        }
    }
    fs::read_to_string(path)
}

fn is_source(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "zm")
}

/// 单文件项目只有一个模块，报错里 `line L, column C: <模块>:<函数>: <信息>` 的 `<模块>` 是多余
/// 的（文件名已经指向它），去掉后读作 `line L, column C: <信息>`。
/// 消息正文里的 `模块:函数`（例如参数为 `main:f`）保留：那些是名字，不是位置标记。
fn strip_function_module(error: &str) -> String {
    let Some((position, rest)) = error.split_once(": ") else {
        return error.to_owned();
    };
    let Some((head, message)) = rest.split_once(": ") else {
        return error.to_owned();
    };
    match head.split_once(':') {
        // `main:main: ...`：模块与函数名都去掉。方法 `main:P.area`、运算符方法的重载
        // `main:P.__sub__#2` 同样去掉。泛型函数的副本已经写成 `f[P]`（见
        // compiler::function_label），留着它：说明是哪种类型的副本出的错。
        Some((module, name))
            if is_identifier(module, true)
                && name
                    .split('#')
                    .next()
                    .is_some_and(|name| name.split('.').all(|part| is_identifier(part, false))) =>
        {
            format!("{position}: {message}")
        }
        // `main: borrow conflict: ...`：错误本身已经没有函数名，只去掉模块名。
        None if is_identifier(head, true) => format!("{position}: {message}"),
        _ => error.to_owned(),
    }
}

/// 诊断里的 `<模块>:<函数>` 前缀只用标识符字符（模块路径可带 `/`）。
fn is_identifier(text: &str, slash: bool) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || (slash && c == '/'))
}

type Parse = fn(&str) -> std::result::Result<compiler::Module, String>;

/// 用 Zamak 写的标准库模块：源码编进编译器，被 `use` 时像普通模块一样加载（模块 id 就是
/// `std/<名字>`）。它们可以再 `use` C 实现的内部模块，例如 `std/_process`。
/// 读程序图标：必须是 `.ico` 文件（开头是 0、0、1、0，再是图像个数）。别的格式明确拒绝，不猜。
fn read_icon(path: &Path) -> Result<Vec<u8>> {
    let bytes =
        fs::read(path).map_err(|e| format!("cannot read the icon {}: {e}", path.display()))?;
    if bytes.len() < 22 || bytes[..4] != [0, 0, 1, 0] || (bytes[4] == 0 && bytes[5] == 0) {
        return Err(format!(
            "icon {} must be a Windows .ico file; convert other images with an image editor or a converter",
            path.display()
        ));
    }
    Ok(bytes)
}

/// 编译器线程的栈大小：检查与生成沿语法树递归，很长、嵌套很深的表达式也不会栈溢出。
pub const STACK: usize = 256 * 1024 * 1024;

const STD_SOURCES: &[(&str, &str)] = &[
    ("std/process", include_str!("../std/process.zm")),
    ("std/json", include_str!("../std/json.zm")),
    ("std/re", include_str!("../std/re.zm")),
    ("std/net", include_str!("../std/net.zm")),
    ("std/http", include_str!("../std/http.zm")),
    ("std/thread", include_str!("../std/thread.zm")),
    ("std/ui", include_str!("../std/ui.zm")),
    ("std/datetime", include_str!("../std/datetime.zm")),
    ("std/sqlite", include_str!("../std/sqlite.zm")),
    ("std/widgets", include_str!("../std/widgets.zm")),
    ("std/cli", include_str!("../std/cli.zm")),
    ("std/bigint", include_str!("../std/bigint.zm")),
    ("std/zlib", include_str!("../std/zlib.zm")),
    ("std/image", include_str!("../std/image.zm")),
    ("std/csv", include_str!("../std/csv.zm")),
    // 不能 `use`：程序写了 `key=` / `reverse=` 时自动加载，见 add_std_sources。
    (compiler::SORT_MODULE, include_str!("../std/_sort.zm")),
];

/// Mbed TLS 的源码（vendor/mbedtls，build.rs 压缩后嵌进来）：程序用到 std/net 时解压到缓存编译。
const MBEDTLS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mbedtls.bin"));

/// 把嵌进来的第三方源码包解压到缓存目录（按内容哈希区分版本），返回目录与包里的文件名。
/// `extra` 是 zam 自己补上的文件（相对路径, 内容），一起计入哈希。先解压到临时目录再改名，
/// 几个 zam 同时构建也不会看到写了一半的文件。
fn unpack_vendor(
    packed: &[u8],
    folder: &str,
    label: &str,
    extra: &[(&str, &str)],
) -> Result<(PathBuf, Vec<String>)> {
    let mut parts: Vec<&[u8]> = vec![packed];
    for (name, text) in extra {
        parts.push(name.as_bytes());
        parts.push(text.as_bytes());
    }
    let digest = hash(&parts);
    let dir = cache_dir()
        .join("vendor")
        .join(format!("{folder}-{:.16}", digest));
    let corrupt = || format!("the embedded {label} archive is corrupt");
    let archive = miniz_oxide::inflate::decompress_to_vec(packed).map_err(|_| corrupt())?;
    let mut files = Vec::new();
    let mut at = 0;
    while at < archive.len() {
        let end = at
            + archive[at..]
                .iter()
                .position(|b| *b == 0)
                .ok_or_else(corrupt)?;
        let name = String::from_utf8_lossy(&archive[at..end]).to_string();
        let size_bytes = archive.get(end + 1..end + 5).ok_or_else(corrupt)?;
        let size = u32::from_le_bytes(size_bytes.try_into().expect("four bytes")) as usize;
        files.push((name, end + 5, size));
        at = end + 5 + size;
    }
    if !dir.join(".complete").exists() {
        let scratch = dir.with_extension(format!("tmp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scratch);
        let contents = files
            .iter()
            .map(|(name, start, size)| (name.as_str(), &archive[*start..start + size]))
            .chain(extra.iter().map(|(name, text)| (*name, text.as_bytes())));
        for (name, bytes) in contents {
            let path = scratch.join(name);
            fs::create_dir_all(path.parent().expect("vendor files are in folders"))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        fs::write(scratch.join(".complete"), b"").map_err(|e| e.to_string())?;
        if fs::rename(&scratch, &dir).is_err() {
            // 另一个 zam 先解压好了：用它的。
            let _ = fs::remove_dir_all(&scratch);
            if !dir.join(".complete").exists() {
                return Err(format!("cannot unpack {label} into {}", dir.display()));
            }
        }
    }
    Ok((dir, files.into_iter().map(|(name, _, _)| name).collect()))
}

/// SQLite 的合并源码（vendor/sqlite）：程序用到 std/sqlite 时解压到缓存编译。
const SQLITE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sqlite.bin"));

/// SQLite 经一个包装文件编译：关掉可加载扩展（不用链接 libdl），其余保持默认（线程安全）。
const SQLITE_WRAPPER: &str = r#"/* Zamak: SQLite without loadable extensions. */
#define SQLITE_OMIT_LOAD_EXTENSION 1
#include "../sqlite3.c"
"#;

fn sqlite_native() -> Result<(PathBuf, package::Native)> {
    let (dir, _) = unpack_vendor(
        SQLITE,
        "sqlite",
        "SQLite",
        &[("zamconfig/zam_sqlite.c", SQLITE_WRAPPER)],
    )?;
    let native = package::Native {
        sources: vec![PathBuf::from("zamconfig/zam_sqlite.c")],
        include: vec![PathBuf::from(".")],
        libraries: if cfg!(windows) {
            Vec::new()
        } else {
            vec!["pthread".into(), "m".into()]
        },
        ..Default::default()
    };
    Ok((dir, native))
}

/// libui-ng 的源码（vendor/libui-ng）：程序用到 std/ui 时解压到缓存编译。
const LIBUI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libui.bin"));

const LIBUI_DRAW_IMAGE_WIN: &str = r#"#include "uipriv_windows.hpp"
#include "draw.hpp"
#include <stdint.h>
#include <stdlib.h>

extern "C" void zam_libui_draw_rgba(uiDrawContext *ctx, double x, double y, double w, double h, int64_t img_w, int64_t img_h, const uint8_t *rgba, double opacity) {
    if (!ctx || !ctx->rt || !rgba || img_w <= 0 || img_h <= 0 || w <= 0.0 || h <= 0.0) return;
    size_t total = (size_t)img_w * (size_t)img_h;
    uint8_t *bgra = (uint8_t *)malloc(total * 4);
    if (!bgra) return;
    for (size_t i = 0; i < total; i++) {
        size_t o = i * 4;
        uint32_t r = rgba[o];
        uint32_t g = rgba[o + 1];
        uint32_t b = rgba[o + 2];
        uint32_t a = rgba[o + 3];
        bgra[o]     = (uint8_t)((b * a + 127) / 255);
        bgra[o + 1] = (uint8_t)((g * a + 127) / 255);
        bgra[o + 2] = (uint8_t)((r * a + 127) / 255);
        bgra[o + 3] = (uint8_t)a;
    }
    D2D1_BITMAP_PROPERTIES props;
    props.pixelFormat.format = DXGI_FORMAT_B8G8R8A8_UNORM;
    props.pixelFormat.alphaMode = D2D1_ALPHA_MODE_PREMULTIPLIED;
    props.dpiX = 96.0f;
    props.dpiY = 96.0f;
    D2D1_SIZE_U size = { (UINT32)img_w, (UINT32)img_h };
    ID2D1Bitmap *bmp = NULL;
    if (SUCCEEDED(ctx->rt->CreateBitmap(size, bgra, (UINT32)(img_w * 4), &props, &bmp)) && bmp) {
        D2D1_RECT_F dst = { (FLOAT)x, (FLOAT)y, (FLOAT)(x + w), (FLOAT)(y + h) };
        ctx->rt->DrawBitmap(bmp, &dst, (FLOAT)opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, NULL);
        bmp->Release();
    }
    free(bgra);
}
"#;

const LIBUI_DRAW_IMAGE_DARWIN: &str = r#"#import "uipriv_darwin.h"
#import "draw.h"
#include <stdint.h>
#include <stdlib.h>

static void zam_release_rgba(void *info, const void *data, size_t size) {
    (void)info; (void)size;
    free((void *)data);
}

void zam_libui_draw_rgba(uiDrawContext *ctx, double x, double y, double w, double h, int64_t img_w, int64_t img_h, const uint8_t *rgba, double opacity) {
    if (!ctx || !ctx->c || !rgba || img_w <= 0 || img_h <= 0 || w <= 0.0 || h <= 0.0) return;
    size_t total = (size_t)img_w * (size_t)img_h;
    uint8_t *buf = (uint8_t *)malloc(total * 4);
    if (!buf) return;
    for (size_t i = 0; i < total; i++) {
        size_t o = i * 4;
        uint32_t r = rgba[o];
        uint32_t g = rgba[o + 1];
        uint32_t b = rgba[o + 2];
        uint32_t a = rgba[o + 3];
        buf[o]     = (uint8_t)((r * a + 127) / 255);
        buf[o + 1] = (uint8_t)((g * a + 127) / 255);
        buf[o + 2] = (uint8_t)((b * a + 127) / 255);
        buf[o + 3] = (uint8_t)a;
    }
    CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
    CGDataProviderRef provider = CGDataProviderCreateWithData(NULL, buf, total * 4, zam_release_rgba);
    if (!cs || !provider) {
        if (provider) CGDataProviderRelease(provider); else free(buf);
        if (cs) CGColorSpaceRelease(cs);
        return;
    }
    CGImageRef image = CGImageCreate(
        (size_t)img_w, (size_t)img_h, 8, 32, (size_t)img_w * 4,
        cs, kCGBitmapByteOrder32Big | kCGImageAlphaPremultipliedLast,
        provider, NULL, true, kCGRenderingIntentDefault
    );
    CGDataProviderRelease(provider);
    CGColorSpaceRelease(cs);
    if (!image) return;
    CGContextRef cg = ctx->c;
    CGContextSaveGState(cg);
    CGContextSetAlpha(cg, (CGFloat)opacity);
    CGContextSetInterpolationQuality(cg, kCGInterpolationHigh);
    CGContextTranslateCTM(cg, (CGFloat)x, (CGFloat)(y + h));
    CGContextScaleCTM(cg, 1.0, -1.0);
    CGContextDrawImage(cg, CGRectMake(0.0, 0.0, (CGFloat)w, (CGFloat)h), image);
    CGContextRestoreGState(cg);
    CGImageRelease(image);
}
"#;

const LIBUI_DRAW_IMAGE_UNIX: &str = r#"#include "uipriv_unix.h"
#include "draw.h"
#include <stdint.h>

void zam_libui_draw_rgba(uiDrawContext *ctx, double x, double y, double w, double h, int64_t img_w, int64_t img_h, const uint8_t *rgba, double opacity) {
    cairo_t *cr;
    cairo_surface_t *surf;
    uint8_t *dst;
    int stride, row, col;
    if (!ctx || !ctx->cr || !rgba || img_w <= 0 || img_h <= 0 || w <= 0.0 || h <= 0.0) return;
    cr = ctx->cr;
    surf = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, (int)img_w, (int)img_h);
    if (!surf || cairo_surface_status(surf) != CAIRO_STATUS_SUCCESS) {
        if (surf) cairo_surface_destroy(surf);
        return;
    }
    cairo_surface_flush(surf);
    dst = cairo_image_surface_get_data(surf);
    stride = cairo_image_surface_get_stride(surf);
    for (row = 0; row < (int)img_h; row++) {
        uint32_t *line = (uint32_t *)(dst + (size_t)row * (size_t)stride);
        const uint8_t *src = rgba + ((size_t)row * (size_t)img_w) * 4;
        for (col = 0; col < (int)img_w; col++) {
            uint32_t r = src[col * 4];
            uint32_t g = src[col * 4 + 1];
            uint32_t b = src[col * 4 + 2];
            uint32_t a = src[col * 4 + 3];
            uint32_t pr = (r * a + 127) / 255;
            uint32_t pg = (g * a + 127) / 255;
            uint32_t pb = (b * a + 127) / 255;
            line[col] = (a << 24) | (pr << 16) | (pg << 8) | pb;
        }
    }
    cairo_surface_mark_dirty(surf);
    cairo_save(cr);
    cairo_translate(cr, x, y);
    cairo_scale(cr, w / (double)img_w, h / (double)img_h);
    cairo_set_source_surface(cr, surf, 0.0, 0.0);
    cairo_pattern_set_filter(cairo_get_source(cr), CAIRO_FILTER_BILINEAR);
    if (opacity >= 1.0) cairo_paint(cr);
    else cairo_paint_with_alpha(cr, opacity);
    cairo_restore(cr);
    cairo_surface_destroy(surf);
}
"#;

/// Windows 上 std/ui 程序的 DPI 声明，链接时与 libui 自带的清单合并成一份嵌进程序。
/// 不声明时，缩放大于 100% 的屏幕上 Windows 把整个窗口按 96 DPI 画好再拉伸，文字发糊（#56）。
/// libui-ng 按系统 DPI 画（Direct2D 的 DPI 取自 GetDeviceCaps，控件按系统字体排版），
/// 不处理 WM_DPICHANGED，所以声明“系统 DPI 感知”，不声明按显示器感知。
const LIBUI_DPI_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
        <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
    </windowsSettings>
</application>
</assembly>
"#;

/// libui-ng 按静态库编进程序：common/ 加上本平台的实现（Windows 是 C++，macOS 是 Objective-C，
/// 其他是用 GTK 3 的 C）。`msvc` 表示用 MSVC 编译与链接。
fn libui_native(msvc: bool) -> Result<(PathBuf, package::Native)> {
    let mut extra = vec![if cfg!(windows) {
        ("windows/zam_draw_image.cpp", LIBUI_DRAW_IMAGE_WIN)
    } else if cfg!(target_os = "macos") {
        ("darwin/zam_draw_image.m", LIBUI_DRAW_IMAGE_DARWIN)
    } else {
        ("unix/zam_draw_image.c", LIBUI_DRAW_IMAGE_UNIX)
    }];
    let extra_path = extra[0].0;
    if cfg!(windows) {
        extra.push(("windows/zam_dpi.manifest", LIBUI_DPI_MANIFEST));
    }
    let (dir, files) = unpack_vendor(LIBUI, "libui-ng", "libui-ng", &extra)?;
    let (platform, extension) = if cfg!(windows) {
        ("windows/", ".cpp")
    } else if cfg!(target_os = "macos") {
        ("darwin/", ".m")
    } else {
        ("unix/", ".c")
    };
    let mut sources: Vec<PathBuf> = files
        .iter()
        .filter(|name| {
            (name.starts_with("common/") && name.ends_with(".c"))
                || (name.starts_with(platform) && name.ends_with(extension))
        })
        .map(PathBuf::from)
        .collect();
    sources.push(PathBuf::from(extra_path));
    let mut native = package::Native {
        sources,
        include: vec![
            PathBuf::from("."),
            PathBuf::from("common"),
            PathBuf::from(platform),
        ],
        flags: vec!["-D_UI_STATIC".into()],
        ..Default::default()
    };
    if cfg!(windows) {
        if !msvc {
            return Err(
                "std/ui on Windows builds with MSVC (Visual Studio Build Tools); MinGW cannot embed the Common Controls manifest yet"
                    .into(),
            );
        }
        native.flags.push("/bigobj".into());
        native.libraries = [
            "user32",
            "kernel32",
            "gdi32",
            "comctl32",
            "uxtheme",
            "msimg32",
            "comdlg32",
            "d2d1",
            "dwrite",
            "ole32",
            "oleaut32",
            "oleacc",
            "uuid",
            "windowscodecs",
        ]
        .map(String::from)
        .to_vec();
        // 原生控件要 Common Controls 6：把 libui 的清单嵌进程序；再合并上 DPI 声明，
        // 高缩放比例的屏幕上文字才清晰（LIBUI_DPI_MANIFEST）。
        native.link_args = vec![
            "/MANIFEST:EMBED".into(),
            format!(
                "/MANIFESTINPUT:{}",
                dir.join("windows").join("libui.manifest").display()
            ),
            format!(
                "/MANIFESTINPUT:{}",
                dir.join("windows").join("zam_dpi.manifest").display()
            ),
        ];
    } else if cfg!(target_os = "macos") {
        native.libraries = vec!["objc".into()];
        native.link_args = ["-framework", "Foundation", "-framework", "AppKit"]
            .map(String::from)
            .to_vec();
    } else {
        let gtk = |what: &str| -> Result<Vec<String>> {
            let output = std::process::Command::new("pkg-config")
                .args([what, "gtk+-3.0"])
                .output()
                .ok()
                .filter(|output| output.status.success())
                .ok_or(
                    "std/ui needs GTK 3 and pkg-config; install them, such as sudo apt install libgtk-3-dev pkg-config",
                )?;
            Ok(String::from_utf8_lossy(&output.stdout)
                .split_whitespace()
                .map(str::to_owned)
                .collect())
        };
        native.flags.extend(gtk("--cflags")?);
        native.link_args = gtk("--libs")?;
        native.libraries = vec!["m".into(), "dl".into()];
    }
    Ok((dir, native))
}

/// Mbed TLS：解压后返回目录与 library/ 下的 .c 文件。配置在原版之上打开线程安全：
/// 先于 include/ 找到的 zamconfig/mbedtls/mbedtls_config.h。
fn mbedtls_sources() -> Result<(PathBuf, Vec<PathBuf>)> {
    let (dir, files) = unpack_vendor(
        MBEDTLS,
        "mbedtls",
        "Mbed TLS",
        &[
            ("zamconfig/mbedtls/mbedtls_config.h", MBEDTLS_CONFIG),
            ("zamconfig/threading_alt.h", MBEDTLS_THREADING),
        ],
    )?;
    let sources = files
        .iter()
        .filter(|name| name.starts_with("library/") && name.ends_with(".c"))
        .map(PathBuf::from)
        .collect();
    Ok((dir, sources))
}

/// Zamak 的 Mbed TLS 配置：原版配置加上线程安全（std/thread 的线程可以同时用 TLS）。
/// Windows 用自己的互斥锁（SRW 锁，见 native.rs 的 TLS_PRELUDE），其他平台用 pthread。
const MBEDTLS_CONFIG: &str = r#"/* Zamak: the stock configuration plus thread safety. */
#include "../../include/mbedtls/mbedtls_config.h"
#define MBEDTLS_THREADING_C
/* Self tests keep an unlocked statistics counter in ecp.c, and nothing calls them. */
#undef MBEDTLS_SELF_TEST
#if defined(_WIN32)
#define MBEDTLS_THREADING_ALT
#else
#define MBEDTLS_THREADING_PTHREAD
#endif
"#;

/// Windows 上 Mbed TLS 的互斥锁类型：一个 SRW 锁（与指针一样大）。
const MBEDTLS_THREADING: &str = r#"/* Zamak: a mutex is a Windows SRW lock, set up by mbedtls_threading_set_alt. */
#ifndef ZAM_THREADING_ALT_H
#define ZAM_THREADING_ALT_H
typedef struct mbedtls_threading_mutex_t { void *lock; } mbedtls_threading_mutex_t;
#endif
"#;

/// 用 Zamak 写的标准库模块的源码（语言服务器用它补全与悬停）。
pub fn std_source(id: &str) -> Option<&'static str> {
    STD_SOURCES
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, source)| *source)
}

/// 标准库模块的名字，不带 `std/`：用 Zamak 写的与内置的都算，`_` 开头的内部模块和 core 不算。
pub fn std_modules() -> &'static BTreeSet<String> {
    static NAMES: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let sources = STD_SOURCES.iter().map(|(id, _)| (*id).to_owned());
        let builtins = native::builtin_functions()
            .filter_map(|(name, _)| name.split_once(':').map(|(module, _)| module.to_owned()));
        sources
            .chain(builtins)
            .filter_map(|id| id.strip_prefix("std/").map(str::to_owned))
            .filter(|name| !name.starts_with('_') && name != "core")
            .collect()
    })
}

pub fn std_module(name: &str) -> bool {
    std_modules().contains(name)
}

/// 标准库模块里有没有这个函数。
pub fn std_function(module: &str, name: &str) -> bool {
    let id = format!("std/{module}");
    native::builtin(&format!("{id}:{name}")).is_some()
        || STD_SOURCES.iter().any(|(source, text)| {
            *source == id
                && text.lines().any(|line| {
                    line.strip_prefix("pub fn ")
                        .and_then(|rest| rest.strip_prefix(name))
                        .is_some_and(|rest| rest.starts_with(['(', '[']))
                })
        })
}

/// 标准库模块不用写 `use`：源码里出现 `json.loads(...)`、`math.pi`，而 `json` 不是那个函数里的
/// 局部名，也不是项目自己的模块或类型，就补上 `use std/json`。
fn import_std(modules: &mut BTreeMap<String, Input>) {
    let own: BTreeSet<(Option<String>, String)> = modules
        .iter()
        .map(|(id, input)| {
            let short = id.rsplit('/').next().unwrap_or(id);
            (input.package.clone(), short.to_owned())
        })
        .collect();
    for input in modules.values_mut() {
        if input.package.as_deref() == Some("std") {
            continue;
        }
        let module = &mut input.module;
        let mut wanted: BTreeSet<String> = module
            .type_names
            .values()
            .filter_map(|name| name.split_once('.'))
            .map(|(root, _)| root.to_owned())
            .filter(|root| std_module(root))
            .collect();
        let mut functions: Vec<&compiler::Function> = module.functions.values().collect();
        functions.sort_by_key(|function| function.position);
        for (line, name) in &module.mentions {
            if wanted.contains(name) || !std_module(name) {
                continue;
            }
            // 写着这一行的函数：从它的声明起，到下一个函数前为止。
            let at = functions.partition_point(|function| function.position.0 <= *line);
            let local = at.checked_sub(1).is_some_and(|at| {
                let function = functions[at];
                let mut locals: BTreeSet<String> = function
                    .params
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect();
                declared(&function.body, &mut locals);
                locals.contains(name)
            });
            if !local {
                wanted.insert(name.clone());
            }
        }
        for name in wanted {
            let taken = own.contains(&(input.package.clone(), name.clone()))
                || module.structs.contains_key(&name)
                || module
                    .imports
                    .iter()
                    .any(|path| path.rsplit('/').next() == Some(name.as_str()));
            if !taken {
                let path = format!("std/{name}");
                module.automatic.insert(path.clone());
                module.imports.push(path);
            }
        }
    }
}

/// 把被导入的 Zamak 标准库模块加进来，直到不再出现新的（标准库模块之间也可以互相导入）。
fn add_std_sources(modules: &mut BTreeMap<String, Input>, parse: Parse) -> Result<()> {
    import_std(modules);
    loop {
        // `sorted(xs, key=f)`、`xs.sort(reverse=True)`：改写成 std/_sort 的泛型函数，所以用到的
        // 模块要导入它（缓存键也因此跟着它变）。每轮都看，新加进来的标准库模块也算。
        for input in modules.values_mut() {
            if !input
                .module
                .imports
                .iter()
                .any(|import| import == compiler::SORT_MODULE)
                && compiler::uses_sort_keywords(&mut input.module)
            {
                input.module.imports.push(compiler::SORT_MODULE.into());
            }
        }
        let wanted: BTreeSet<String> = modules
            .values()
            .flat_map(|input| input.module.imports.iter().cloned())
            .filter(|import| !modules.contains_key(import))
            .collect();
        let mut added = false;
        for (id, source) in STD_SOURCES {
            if !wanted.contains(*id) {
                continue;
            }
            let path = PathBuf::from(format!("<{id}>.zm"));
            let module = parse(source).map_err(|e| format!("{}: {e}", path.display()))?;
            modules.insert(
                (*id).to_owned(),
                Input {
                    source: (*source).to_owned(),
                    module,
                    path,
                    package: Some("std".into()),
                },
            );
            added = true;
        }
        if !added {
            return Ok(());
        }
    }
}

fn scan(
    dir: &Path,
    base: &Path,
    modules: &mut BTreeMap<String, Input>,
    parse: Parse,
) -> Result<()> {
    for item in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let item = item.map_err(|e| e.to_string())?;
        let kind = item.file_type().map_err(|e| e.to_string())?;
        let path = item.path();
        if kind.is_symlink() {
            return Err(format!(
                "symlink source is not supported: {}",
                path.display()
            ));
        }
        if kind.is_dir() {
            scan(&path, base, modules, parse)?;
        } else if is_source(&path) {
            let id = path
                .strip_prefix(base)
                .unwrap()
                .with_extension("")
                .to_str()
                .ok_or("module path must be UTF-8")?
                .replace('\\', "/");
            if !id.split('/').all(identifier) {
                return Err(format!("invalid module path {id}"));
            }
            let source = read_source(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let module = parse(&source).map_err(|e| compiler::located(path.display(), &e))?;
            if modules
                .insert(
                    id.clone(),
                    Input {
                        source,
                        module,
                        path,
                        package: None,
                    },
                )
                .is_some()
            {
                return Err(format!("duplicate module {id}"));
            }
        }
    }
    Ok(())
}

/// 把依赖包的模块挂到包名下：`src/geo.zm` 是 `包名/geo`，与包同名的 `src/包名.zm` 就是 `包名`。
/// 包内部的 `use geo` 改写成限定后的名字；指向别的包或标准库的导入不变。
fn load_package(
    name: &str,
    package: &package::Package,
    modules: &mut BTreeMap<String, Input>,
    parse: Parse,
) -> Result<()> {
    let base = package.dir.join(&package.manifest.modules);
    let mut own = BTreeMap::new();
    scan(&base, &base, &mut own, parse)?;
    let qualified = |id: &str| {
        if id == name {
            name.to_owned()
        } else {
            format!("{name}/{id}")
        }
    };
    let local: BTreeSet<String> = own.keys().cloned().collect();
    for (id, mut input) in own {
        for import in &mut input.module.imports {
            if local.contains(import.as_str()) {
                *import = qualified(import);
            }
        }
        input.package = Some(name.to_owned());
        let id = qualified(&id);
        if modules.insert(id.clone(), input).is_some() {
            return Err(format!("duplicate module {id}"));
        }
    }
    Ok(())
}

pub fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Project {
    pub fn load(input: &Path) -> Result<Self> {
        Self::load_with(input, compiler::parse, Some(false))
    }

    /// 命令行的 `--noconsole` 与 `--icon <文件>`：盖过 `zam.toml` 里的 `[app]`。图标路径相对当前目录。
    pub fn with_app(mut self, noconsole: bool, icon: Option<PathBuf>) -> Self {
        self.app.noconsole |= noconsole;
        if let Some(icon) = icon {
            self.app.icon = Some(std::path::absolute(&icon).unwrap_or(icon));
        }
        self
    }

    /// `zam update`：忽略 `zam.lock`，把每个 git 依赖的 rev 重新解析成最新的提交。
    pub fn load_updating(input: &Path) -> Result<Self> {
        Self::load_with(input, compiler::parse, Some(true))
    }

    /// `zam fmt` 用：行首 Tab 先展开再解析，Tab 缩进的文件也能被格式化。只整理项目自己的模块，
    /// 不读依赖。
    pub fn load_for_format(input: &Path) -> Result<Self> {
        Self::load_with(
            input,
            |source| compiler::parse(&compiler::expand_tabs(source)),
            None,
        )
    }

    /// 清单文件的路径：目录下的 `zam.toml`，或者直接给出的文件。
    pub fn manifest_path(input: &Path) -> PathBuf {
        if input.is_dir() {
            input.join("zam.toml")
        } else {
            input.into()
        }
    }

    /// `dependencies` 为 None 时不解析依赖（格式化），Some(update) 时解析，update 表示忽略锁文件。
    fn load_with(input: &Path, parse: Parse, dependencies: Option<bool>) -> Result<Self> {
        if is_source(input) {
            let source = read_source(input).map_err(|e| e.to_string())?;
            let module = parse(&source).map_err(|e| compiler::located(input.display(), &e))?;
            let mut modules = BTreeMap::from([(
                "main".into(),
                Input {
                    source,
                    module,
                    path: input.to_path_buf(),
                    package: None,
                },
            )]);
            if dependencies.is_some() {
                add_std_sources(&mut modules, parse)?;
            }
            return Ok(Self {
                name: "main".into(),
                root: input.parent().unwrap_or(Path::new(".")).into(),
                entry: "main".into(),
                single: true,
                modules,
                native: Vec::new(),
                app: package::App::default(),
                library: false,
                version: None,
                description: None,
            });
        }
        let manifest = Self::manifest_path(input);
        let config = package::manifest(&manifest, true)?;
        let name = config.name.clone();
        let module_path = config.modules.clone();
        let entry = match &config.entry {
            Some(entry_path) => {
                let entry = entry_path
                    .strip_prefix(&module_path)
                    .map_err(|_| "entry must be inside modules")?;
                if !is_source(entry) {
                    return Err("entry must be a .zm file".into());
                }
                Some(
                    entry
                        .with_extension("")
                        .to_str()
                        .ok_or("entry must be UTF-8")?
                        .replace('\\', "/"),
                )
            }
            None => None,
        };
        let root = manifest.parent().unwrap_or(Path::new(".")).to_owned();
        let base = root.join(module_path);
        let mut modules = BTreeMap::new();
        scan(&base, &base, &mut modules, parse)?;
        let library = entry.is_none();
        let entry = match entry {
            Some(entry) if modules.contains_key(&entry) => entry,
            Some(entry) => return Err(format!("missing entry module {entry}")),
            // 库：按名字排第一的模块（与包同名的根模块优先）。
            None => {
                if modules.contains_key(&name) {
                    name.clone()
                } else {
                    modules
                        .keys()
                        .next()
                        .cloned()
                        .ok_or_else(|| format!("{} has no .zm files", base.display()))?
                }
            }
        };
        let mut native = vec![(root.clone(), config.native.clone())];
        if let Some(update) = dependencies {
            let packages = package::resolve(
                &root,
                &config.dependencies,
                &cache_dir().join("packages"),
                update,
            )?;
            for (dependency, package) in &packages {
                if let Some(id) = modules
                    .keys()
                    .find(|id| *id == dependency || id.starts_with(&format!("{dependency}/")))
                {
                    return Err(format!(
                        "module {id} has the same name as the dependency {dependency}; rename one of them"
                    ));
                }
                load_package(dependency, package, &mut modules, parse)?;
                native.push((package.dir.clone(), package.manifest.native.clone()));
            }
            add_std_sources(&mut modules, parse)?;
        }
        let app = package::App {
            noconsole: config.app.noconsole,
            icon: config.app.icon.as_ref().map(|icon| root.join(icon)),
        };
        Ok(Self {
            name,
            root,
            entry,
            single: false,
            modules,
            native,
            app,
            library,
            version: config.version,
            description: config.description.clone(),
        })
    }

    fn resolve(&self, module: &str, call: &str) -> Result<String> {
        // `Point.origin()`：本模块结构体或枚举里声明的函数，函数表里就叫 `Point.origin`。
        let owner = call
            .split_once('.')
            .is_some_and(|(alias, _)| self.modules[module].module.structs.contains_key(alias));
        let (target, name) = if owner {
            (module, call)
        } else if let Some((alias, name)) = call.split_once('.') {
            let matches: Vec<_> = self.modules[module]
                .module
                .imports
                .iter()
                .filter(|path| path.rsplit('/').next() == Some(alias))
                .collect();
            // 项目自己的模块要写 `use`：直接说要加哪一行。
            if matches.is_empty() {
                let own = self
                    .modules
                    .keys()
                    .find(|id| *id != module && id.rsplit('/').next() == Some(alias));
                if let Some(own) = own {
                    return Err(format!(
                        "{module}: {call} requires use {own}; add `use {own}` at the top of the file"
                    ));
                }
                return Err(format!("{module}: no variable or module is named {alias}"));
            }
            if matches.len() != 1 {
                return Err(format!("{module}: ambiguous import for {call}"));
            }
            (matches[0].as_str(), name)
        } else {
            (module, call)
        };
        if target.starts_with("std/") && !self.modules.contains_key(target) {
            let qualified = format!("{target}:{name}");
            return if native::builtin(&qualified).is_some() {
                Ok(qualified)
            } else {
                Err(format!(
                    "{module}: unknown function {call}{}",
                    self.known_functions(target, name)
                ))
            };
        }
        let function = self
            .modules
            .get(target)
            .and_then(|input| input.module.functions.get(name))
            .ok_or_else(|| {
                let known = match target == module {
                    true => String::new(),
                    false => self.known_functions(target, name),
                };
                format!("{module}: unknown function {call}{known}")
            })?;
        if target != module && !function.public {
            return Err(format!("{module}: {call} is private"));
        }
        Ok(format!("{target}:{name}"))
    }

    /// 没有这个结构体或枚举：是 Python 的类就给出写法，否则列出名字相近的。
    fn unknown_struct(&self, module: &str, name: &str) -> String {
        let unknown = format!("unknown struct {name}");
        if let Some(hint) = crate::python::function(name).or_else(|| crate::python::type_name(name))
        {
            return format!("{unknown}; {hint}");
        }
        if name.len() == 1 {
            return format!(
                "{unknown}; a type parameter is declared after the function name, such as fn first[{name}](xs: &[{name}]) -> {name}:"
            );
        }
        let known = self.modules.get(module).into_iter();
        let known = known.flat_map(|input| input.module.structs.keys());
        match compiler::similar(name, known.map(String::as_str)) {
            near if near.is_empty() => unknown,
            near => format!("{unknown}; the closest names are {}", near.join(", ")),
        }
    }
    /// 模块里没有 `name` 时，报错末尾列出它有的函数；函数多的模块只列名字相近的。
    fn known_functions(&self, target: &str, name: &str) -> String {
        let prefix = format!("{target}:");
        let mut names: Vec<String> = native::builtin_functions()
            .filter_map(|(id, _)| id.strip_prefix(&prefix).map(str::to_owned))
            .collect();
        if let Some(input) = self.modules.get(target) {
            let functions = input.module.functions.iter();
            names.extend(
                functions
                    .filter(|(name, function)| function.public && !name.contains('.'))
                    .map(|(name, _)| name.clone()),
            );
        }
        names.sort();
        names.dedup();
        if names.len() > 16 {
            names = compiler::similar(name, names.iter().map(String::as_str));
            return match names.is_empty() {
                true => String::new(),
                false => format!("; the closest names are {}", names.join(", ")),
            };
        }
        let alias = target.rsplit('/').next().unwrap_or(target);
        match names.is_empty() {
            true => String::new(),
            false => format!("; the functions of {alias} are {}", names.join(", ")),
        }
    }

    /// 模块在磁盘上的真实路径，供 `zam fmt` 就地重写。
    pub fn module_paths(&self) -> Vec<PathBuf> {
        self.modules
            .values()
            .filter(|input| input.package.is_none())
            .map(|input| input.path.clone())
            .collect()
    }

    /// `zam doc` 用：项目自己的模块（不含依赖包），给出模块 id、源码与路径。
    pub fn sources(&self) -> Vec<(&String, &str, &Path)> {
        self.modules
            .iter()
            .filter(|(_, input)| input.package.is_none())
            .map(|(id, input)| (id, input.source.as_str(), input.path.as_path()))
            .collect()
    }

    /// 项目名与描述（`zam doc` 的页面标题与副标题）。
    pub fn summary(&self) -> (&str, Option<&str>) {
        (&self.name, self.description.as_deref())
    }

    pub fn check(&self) -> Result<()> {
        self.check_with(self.library).map(|_| ())
    }

    /// 测试函数：各模块里名字以 `test_` 开头的函数（`模块:test_x`），按名字排序。
    pub fn tests(&self) -> Result<Vec<String>> {
        let mut tests = Vec::new();
        for (id, input) in &self.modules {
            // 依赖包里的测试由包自己运行。
            if input.package.is_some() {
                continue;
            }
            for (name, function) in &input.module.functions {
                if !name.starts_with("test_") {
                    continue;
                }
                if !function.params.is_empty()
                    || function.result != compiler::Type::Unit
                    || !function.generics.is_empty()
                {
                    return Err(self.located(
                        id,
                        function.position,
                        format!(
                            "test function {name} must take no parameters and return nothing, such as fn {name}():"
                        ),
                    ));
                }
                tests.push(format!("{id}:{name}"));
            }
        }
        Ok(tests)
    }

    /// 检查并返回链接好的模块，生成代码用它。测试时不要求 `fn main()`。
    fn check_with(&self, testing: bool) -> Result<Module> {
        if !testing {
            self.modules[&self.entry]
                .module
                .functions
                .get("main")
                .ok_or("entry module requires fn main()")?;
        }
        for (id, input) in &self.modules {
            for import in &input.module.imports {
                if !matches!(
                    import.as_str(),
                    "std/io"
                        | "std/fmt"
                        | "std/string"
                        | "std/bytes"
                        | "std/hashlib"
                        | "std/base64"
                        | "std/_process"
                        | "std/_re"
                        | "std/_datetime"
                        | "std/fs"
                        | "std/env"
                        | "std/math"
                        | "std/time"
                        | "std/random"
                        | "std/path"
                ) && !self.modules.contains_key(import)
                {
                    // 导入不携带位置，就在源码里找 `use <名字>` 那一行：报错能直接指到它。
                    let position = input
                        .source
                        .lines()
                        .position(|line| {
                            line.trim_start()
                                .strip_prefix("use ")
                                .is_some_and(|rest| rest.trim() == import)
                        })
                        .map_or((1, 1), |index| (index + 1, 1));
                    return Err(self.located(id, position, format!("missing module {import}")));
                }
            }
        }
        let mut keys = BTreeMap::new();
        for id in self.modules.keys() {
            self.key(id, &mut keys, &mut BTreeSet::new())?;
        }
        // 检查时可能推断出新的元组类型（`let t = (1, "a")`）：重新链接后再检查，直到不再出现新的。
        let entry = if testing {
            String::new()
        } else {
            format!("{}:main", self.entry)
        };
        // 泛型函数的新副本同理：副本里再调用泛型函数时会生成更多副本，直到不再增加。
        compiler::forget_instance_sites();
        let result = loop {
            let counts = || {
                (
                    compiler::linked_tuple_count(),
                    compiler::instance_count(),
                    compiler::struct_instance_count(),
                )
            };
            let known = counts();
            let mut linked = self.linked()?;
            let result = compiler::check(&mut linked, &entry);
            if counts() == known {
                break result.map(|()| linked);
            }
        };
        result.map_err(|errors| {
            errors
                .split(compiler::DIAGNOSTIC_SEPARATOR)
                .map(|error| self.located_function(error.to_owned()))
                .collect::<Vec<_>>()
                .join(&compiler::DIAGNOSTIC_SEPARATOR.to_string())
        })
    }

    fn linked(&self) -> Result<Module> {
        compiler::remember_library_modules(
            self.modules
                .iter()
                .filter(|(_, input)| input.package.is_some())
                .map(|(id, _)| id.clone())
                .collect(),
        );
        let mut linked = Module {
            structs: BTreeMap::new(),
            type_names: BTreeMap::new(),
            imports: Vec::new(),
            mentions: BTreeSet::new(),
            automatic: BTreeSet::new(),
            functions: BTreeMap::new(),
            constants: BTreeMap::new(),
            field_spots: BTreeMap::new(),
        };
        for (id, input) in &self.modules {
            let spots = input.module.field_spots.iter();
            let spots = spots.map(|(field, spot)| (format!("{id}:{field}"), *spot));
            linked.field_spots.extend(spots);
            for (name, structure) in &input.module.structs {
                let mut structure = structure.clone();
                for (_, ty) in &mut structure.fields {
                    self.resolve_type(id, ty)?;
                }
                for (default, position) in structure.defaults.iter_mut().flatten() {
                    self.resolve_expr(id, &BTreeSet::new(), default)
                        .map_err(|error| self.located(id, *position, error))?;
                }
                linked.structs.insert(format!("{id}:{name}"), structure);
            }
            for (name, function) in &input.module.functions {
                let mut function = function.clone();
                let position = function.position;
                for (_, ty) in function.params.iter_mut().chain(function.bounds.iter_mut()) {
                    self.resolve_type(id, ty)
                        .map_err(|error| self.located(id, position, error))?;
                }
                self.resolve_type(id, &mut function.result)
                    .map_err(|error| self.located(id, position, error))?;
                if let Some(error) = &mut function.error {
                    self.resolve_type(id, error)
                        .map_err(|error| self.located(id, position, error))?;
                }
                let mut locals: BTreeSet<String> = function
                    .params
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect();
                declared(&function.body, &mut locals);
                // 不支持遮蔽：局部名不能和本模块的常量同名。
                if let Some(name) = locals
                    .iter()
                    .find(|name| input.module.constants.contains_key(name.as_str()))
                {
                    return Err(self.located(
                        id,
                        position,
                        format!("{name} is already a constant; choose another name for the local"),
                    ));
                }
                self.resolve_body(id, &locals, &mut function.body)?;
                for default in function.defaults.iter_mut().flatten() {
                    self.resolve_expr(id, &BTreeSet::new(), default)
                        .map_err(|error| self.located(id, position, error))?;
                }
                linked.functions.insert(format!("{id}:{name}"), function);
            }
        }
        // 要在检查之前改写的函数（`thread.spawn` 与按标注推断的泛型调用，见 compiler::rewrite_block）：
        // 模块里写的非泛型函数。改写放在最后，那时结构体表已经齐了（合成 JSON 转换要看字段）。
        let rewrite: Vec<String> = linked
            .functions
            .iter()
            .filter(|(_, function)| function.generics.is_empty())
            .map(|(name, _)| name.clone())
            .collect();
        linked.functions.extend(native::builtin_functions());
        // 泛型函数按类型生成的副本（检查时生成，名字形如 `模块:largest[Int]`）。
        linked.functions.extend(compiler::instances());
        // 元组没有声明，按结构登记过的都放进来；字段名是项号 `0`、`1`……
        for (name, fields) in compiler::linked_tuples() {
            linked.structs.insert(
                name,
                compiler::Struct {
                    public: true,
                    fields: fields
                        .into_iter()
                        .enumerate()
                        .map(|(i, ty)| (i.to_string(), ty))
                        .collect(),
                    variants: Vec::new(),
                    generics: Vec::new(),
                    handle: None,
                    interface: false,
                    defaults: Vec::new(),
                },
            );
        }
        linked
            .structs
            .insert(compiler::OPTION.into(), compiler::option());
        for (name, function) in compiler::option_methods() {
            linked.functions.entry(name).or_insert(function);
        }
        // 泛型结构体与枚举按用到的类型实参生成实例（`Option[Int]`），字段里的类型参数换成实参。
        // 实例的字段可能又用到新的实例（`Page[i64]` 里的 `Option[i64]`），所以一直做到没有新的为止。
        let mut done = BTreeSet::new();
        for depth in 0.. {
            if compiler::struct_instance_count() > 10_000 {
                return Err(
                    "too many generic type instances; a generic type may expand without end".into(),
                );
            }
            let mut found = compiler::struct_instances();
            found.retain(|(_, _, name)| done.insert(name.clone()));
            if found.is_empty() {
                break;
            }
            // `struct N[T]: more: [N[Option[T]]]`：每一层都用到更大的类型，没有尽头。
            if depth > 64 {
                let mut all = compiler::struct_instances();
                all.retain(|(template, _, _)| template != compiler::OPTION);
                let largest = all.iter().max_by_key(|(_, _, name)| name.len());
                let short = largest.map_or("Option", |(template, _, _)| {
                    template.rsplit(':').next().unwrap_or(template)
                });
                return Err(format!(
                    "the generic type {short} never ends: a field of it needs a larger {short}, and so on; use the same type arguments in the field"
                ));
            }
            for (template, args, name) in found {
                let Some(declaration) = linked.structs.get(&template) else {
                    continue;
                };
                let short = template.rsplit(':').next().unwrap_or(&template);
                if declaration.generics.len() != args.len() {
                    return Err(format!(
                        "type argument count mismatch for {short}: it takes {}",
                        declaration.generics.len()
                    ));
                }
                let mut instance = declaration.clone();
                instance.fields =
                    compiler::substitute_fields(&declaration.generics, &args, &declaration.fields)?;
                instance.generics.clear();
                linked.structs.insert(name, instance);
            }
        }
        compiler::note_plain(&linked.structs);
        for name in rewrite {
            let mut body =
                std::mem::take(&mut linked.functions.get_mut(&name).expect("listed").body);
            let rewritten = compiler::rewrite_function(&linked.functions, &name, &mut body);
            linked.functions.get_mut(&name).expect("listed").body = body;
            rewritten.map_err(|error| {
                self.located_function(error.replacen(": ", &format!(": {name}: "), 1))
            })?;
        }
        Ok(linked)
    }

    /// 把类型里的结构体 id（结构体本身、它的借用、列表元素或字典值，包括嵌套容器里的）
    /// 换成按模块限定的 id。
    fn resolve_type(&self, module: &str, ty: &mut compiler::Type) -> Result<()> {
        use compiler::Type;
        match ty {
            Type::Record(id) | Type::RecordRef(id, _) => self.resolve_record(module, id),
            Type::List(elem) | Type::ListRef(elem, _) => self.resolve_elem(module, elem),
            Type::Map(key, value) | Type::MapRef(key, value, _) => {
                self.resolve_elem(module, key)?;
                self.resolve_elem(module, value)
            }
            // 函数类型：参数与结果限定后重新登记，得到新的编号。
            Type::Func(id) | Type::FuncRef(id) => {
                let (mut params, mut result) = compiler::func_sig(*id);
                for param in &mut params {
                    self.resolve_type(module, param)?;
                }
                self.resolve_type(module, &mut result)?;
                let mut error = compiler::func_error(*id);
                if let Some(error) = &mut error {
                    self.resolve_type(module, error)?;
                }
                *id = compiler::func_type_full(params, result, error);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn resolve_elem(&self, module: &str, elem: &mut compiler::Elem) -> Result<()> {
        use compiler::Elem;
        match elem {
            Elem::Record(id) => self.resolve_record(module, id),
            // 内层类型改写后重新登记，得到新的编号。
            Elem::Nested(id) => {
                let mut inner = compiler::nested(*id);
                self.resolve_type(module, &mut inner)?;
                *elem = compiler::nest(inner);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn resolve_record(&self, module: &str, id: &mut u64) -> Result<()> {
        let name = self.modules[module]
            .module
            .type_names
            .get(id)
            .ok_or("unknown type name")?;
        // 泛型函数的类型参数：调用时才换成具体类型。
        if name.starts_with("$param:") {
            return Ok(());
        }
        // `Option[i64]`：模板名按模块限定，类型实参也限定，换成实例的编号。
        if let Some((template, mut args)) = compiler::application(*id) {
            let mut constructor = Expr::Record(template.clone(), Vec::new());
            self.resolve_expr(module, &BTreeSet::new(), &mut constructor)?;
            let Expr::Record(qualified, _) = constructor else {
                unreachable!("record constructor")
            };
            let count = self.declared_generics(&qualified);
            if count != Some(args.len()) {
                let short = template.rsplit('.').next().unwrap_or(&template);
                return Err(match count {
                    Some(0) | None => format!("{short} is not generic; write it without [...]"),
                    Some(count) => {
                        format!("type argument count mismatch for {short}: it takes {count}")
                    }
                });
            }
            for arg in &mut args {
                self.resolve_type(module, arg)?;
            }
            *id = compiler::struct_instance(&qualified, args);
            return Ok(());
        }
        // 元组：各项类型限定后重新登记，同样的结构在所有模块里是同一个类型。
        if name.starts_with('(') {
            let mut fields = compiler::tuple_fields(*id).ok_or("unknown tuple type")?;
            for field in &mut fields {
                self.resolve_type(module, field)?;
            }
            *id = compiler::linked_tuple(fields);
            return Ok(());
        }
        let mut constructor = Expr::Record(name.clone(), Vec::new());
        self.resolve_expr(module, &BTreeSet::new(), &mut constructor)?;
        if let Expr::Record(qualified, _) = constructor {
            if let Some(count @ 1..) = self.declared_generics(&qualified) {
                let short = name.rsplit('.').next().unwrap_or(name);
                let params = vec!["i64"; count].join(", ");
                return Err(format!(
                    "{short} takes {count} type argument(s); write it as {short}[{params}]"
                ));
            }
            *id = compiler::record_id(&qualified);
        }
        Ok(())
    }

    /// 限定名对应的结构体或枚举声明了几个类型参数；找不到时为 None。
    fn declared_generics(&self, qualified: &str) -> Option<usize> {
        if qualified == compiler::OPTION {
            return Some(1);
        }
        let (module, name) = qualified.rsplit_once(':')?;
        self.modules
            .get(module)?
            .module
            .structs
            .get(name)
            .map(|s| s.generics.len())
    }

    /// 模块解析期错误此前不带位置，AI 只能从 message 里抠模块名。指令级位置已经在
    /// `Block` 里，这里直接复用；粒度与类型检查器一致（都指向语句起始），不假装更精确。
    fn located(&self, module: &str, position: (usize, usize), error: String) -> String {
        // catch 内部的语句已定位，外层表达式不能覆盖更精确的位置。
        if self
            .modules
            .get(module)
            .is_some_and(|input| error.starts_with(&format!("{}: line ", input.path.display())))
        {
            return error;
        }
        // 单文件项目只有一个模块：报错里 `<模块>:` 前缀是多余的（文件名已经指出位置）。
        let error = if self.single {
            match error.strip_prefix(&format!("{module}: ")) {
                Some(rest) => rest.to_owned(),
                None => error,
            }
        } else {
            error
        };
        self.with_module_path(
            module,
            format!("line {}, column {}: {error}", position.0, position.1),
        )
    }

    /// `compiler::check` 的错误自带 `line L, column C`，但函数名是链接后的 `模块:函数`、
    /// 不含文件路径；项目模式下 `main.rs` 因此只能把 `file` 退化成项目目录。这里按前缀
    /// 里的模块补回真实路径，使诊断契约里的 `file` 与解析期错误保持一致。
    fn located_function(&self, error: String) -> String {
        let Some((position, rest)) = error.split_once(": ") else {
            return error;
        };
        if !position.starts_with("line ") {
            return error;
        }
        let Some((module, label)) = rest.split_once(':') else {
            return error;
        };
        let module = module.to_string();
        // 泛型副本的开头写成 `std/json:json.encode[Date]`（见 compiler::report_head）：模块只用来
        // 找文件，报错里留 `json.encode[Date]`，说明是哪种类型的副本出的错。
        let error = if label
            .split(": ")
            .next()
            .is_some_and(|head| head.contains('['))
        {
            format!("{position}: {label}")
        } else {
            error
        };
        let error = if self.single {
            strip_function_module(&error)
        } else {
            error
        };
        self.with_module_path(&module, error)
    }

    fn with_module_path(&self, module: &str, error: String) -> String {
        match self.modules.get(module) {
            Some(input) => format!("{}: {error}", input.path.display()),
            None => error,
        }
    }

    fn resolve_body(
        &self,
        module: &str,
        locals: &BTreeSet<String>,
        body: &mut Block,
    ) -> Result<()> {
        // `for n in NAMES`（NAMES 是字符串、列表或字典常量）：循环的对象是名字，换成循环前的隐藏局部变量，
        // 同 `for n in [..]` 的写法。
        let mut index = 0;
        while index < body.len() {
            let (instruction, position) = &body[index];
            let position = *position;
            if let Instruction::Each(_, _, container, _, _, _) = instruction {
                let path = container.clone();
                let target = match path.split_once('.') {
                    Some((root, field)) => Expr::Field(root.into(), field.into()),
                    None => Expr::Variable(path.clone()),
                };
                if !locals.contains(path.split('.').next().unwrap_or(&path)) {
                    if let Some(value @ (Expr::Text(_) | Expr::Array(_) | Expr::MapLit(_))) = self
                        .constant_use(module, locals, &target)
                        .map_err(|error| self.located(module, position, error))?
                    {
                        let hidden = format!("$for_const_{}_{}", position.0, position.1);
                        if let (Instruction::Each(_, _, container, _, _, _), _) = &mut body[index] {
                            *container = hidden.clone();
                        }
                        body.insert(
                            index,
                            (Instruction::Let(hidden, false, None, value), position),
                        );
                        index += 1;
                    } else if let (
                        Instruction::Each(a, b, _, _, compiler::Walk::Items, nested),
                        _,
                    ) = &body[index]
                    {
                        // `for a, b in shop.items():`，shop 是模块：调用它的 items 函数。
                        let mut call = compiler::items_call(a, b, &path, nested);
                        if let (Instruction::Let(_, _, _, value), _) = &mut call[0] {
                            if let Expr::Method(_, method, _) = &value {
                                *value = Expr::Call(format!("{path}.{method}"), Vec::new());
                            }
                        }
                        body.splice(index..=index, call);
                        index += 1;
                    }
                }
            }
            index += 1;
        }
        for (instruction, position) in body {
            let position = *position;
            // `print(x)` 就是 Python 的 print：多个值用空格连起来，`end=`、`flush=` 同 Python；
            // 模块自己定义了 print 时用自己的。
            if let Instruction::Call(Expr::Call(name, args)) = instruction {
                if name == "print" && !self.modules[module].module.functions.contains_key("print") {
                    *instruction = compiler::print_instruction("print", std::mem::take(args))
                        .map_err(|error| self.located(module, position, error))?;
                }
            }
            if let Instruction::Let(_, _, Some(ty), _) = instruction {
                self.resolve_type(module, ty)
                    .map_err(|error| self.located(module, position, error))?;
            }
            if let Instruction::Assign(name, _)
            | Instruction::AssignField(name, _, _)
            | Instruction::AssignIndex(name, _, _)
            | Instruction::AssignIndexField(name, _, _, _) = instruction
            {
                if !locals.contains(name.as_str())
                    && self.modules[module]
                        .module
                        .constants
                        .contains_key(name.as_str())
                {
                    return Err(self.located(
                        module,
                        position,
                        format!("cannot assign to the constant {name}"),
                    ));
                }
            }
            let expr = match instruction {
                Instruction::Let(_, _, _, expr)
                | Instruction::Unpack(_, _, expr)
                | Instruction::Assign(_, expr)
                | Instruction::Rebind(_, expr)
                | Instruction::AssignField(_, _, expr)
                | Instruction::Print(expr)
                | Instruction::Call(expr)
                | Instruction::Fail(expr) => Some(expr),
                Instruction::Return(expr) => expr.as_mut(),
                Instruction::AssignIndex(_, index, expr)
                | Instruction::AssignIndexField(_, index, _, expr) => {
                    self.resolve_expr(module, locals, index)
                        .map_err(|error| self.located(module, position, error))?;
                    Some(expr)
                }
                Instruction::If(condition, yes, no) => {
                    self.resolve_body(module, locals, yes)?;
                    self.resolve_body(module, locals, no)?;
                    Some(condition)
                }
                Instruction::While(condition, nested) => {
                    self.resolve_body(module, locals, nested)?;
                    Some(condition)
                }
                Instruction::For(_, start, end, nested) => {
                    self.resolve_expr(module, locals, start)
                        .map_err(|error| self.located(module, position, error))?;
                    self.resolve_body(module, locals, nested)?;
                    Some(end)
                }
                Instruction::Each(_, _, _, _, _, nested) => {
                    self.resolve_body(module, locals, nested)?;
                    None
                }
                Instruction::Match(scrutinee, arms) => {
                    for (_, body) in arms {
                        self.resolve_body(module, locals, body)?;
                    }
                    Some(scrutinee)
                }
                Instruction::Break | Instruction::Continue => None,
            };
            if let Some(expr) = expr {
                self.resolve_expr(module, locals, expr)
                    .map_err(|error| self.located(module, position, error))?;
            }
        }
        Ok(())
    }

    /// 常量的用法换成它的字面量：本模块的 `LIMIT`、导入模块的 `config.LIMIT`，以及字符串常量的
    /// 借用 `&NAME`（`&string` 参数本来就接受字符串字面量）。不是常量时返回 None。
    fn constant_use(
        &self,
        module: &str,
        locals: &BTreeSet<String>,
        expr: &Expr,
    ) -> Result<Option<Expr>> {
        let (path, borrowed) = match expr {
            Expr::Variable(name) => (name.clone(), false),
            Expr::Borrow(name, false) => (name.clone(), true),
            Expr::Field(root, field) => (format!("{root}.{field}"), false),
            _ => return Ok(None),
        };
        let (target, name) = match path.split_once('.') {
            None => (module.to_owned(), path.as_str()),
            Some((alias, name)) if !name.contains('.') && !locals.contains(alias) => {
                let imports: Vec<_> = self.modules[module]
                    .module
                    .imports
                    .iter()
                    .filter(|p| p.rsplit('/').next() == Some(alias))
                    .collect();
                match imports.as_slice() {
                    [target] if self.modules.contains_key(target.as_str()) => {
                        ((*target).clone(), name)
                    }
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        };
        if target == module && locals.contains(name) {
            return Ok(None);
        }
        let Some(constant) = self.modules[&target].module.constants.get(name) else {
            return Ok(None);
        };
        if target != module && !constant.public {
            return Err(format!(
                "private constant {path}; declare it with pub const"
            ));
        }
        // 借用常量：字符串当 `&string`，列表与字典当 `&[T]`、`&{K: V}`（字面量本来就能这样传）。
        if borrowed
            && !matches!(
                constant.value,
                Expr::Text(_) | Expr::Array(_) | Expr::MapLit(_)
            )
        {
            return Err(format!(
                "cannot borrow the constant {path}; only string, list and map constants can be borrowed"
            ));
        }
        Ok(Some(constant.value.clone()))
    }

    /// 实参：关键字实参 `key=value` 只解析里面的值，归位留给 `bind_args`。
    fn resolve_args(
        &self,
        module: &str,
        locals: &BTreeSet<String>,
        args: &mut [Expr],
    ) -> Result<()> {
        for arg in args {
            match arg {
                Expr::Call(name, inner) if name.starts_with("$kw:") => {
                    self.resolve_expr(module, locals, &mut inner[0])?
                }
                _ => self.resolve_expr(module, locals, arg)?,
            }
        }
        Ok(())
    }

    /// 普通函数调用按参数表排好实参：关键字实参归位，没写的参数用默认值（在被调函数的模块里解析）。
    /// 返回调用之前要先求好的值，见 `order::keywords`。
    fn bind_call(&self, name: &str, args: &mut Vec<Expr>) -> Result<Vec<Instruction>> {
        let keywords = args.iter().any(|arg| compiler::keyword_arg(arg).is_some());
        let callee = name.split_once(':').and_then(|(target, short)| {
            self.modules
                .get(target)
                .and_then(|input| input.module.functions.get(short))
                .map(|function| (target, function))
        });
        let Some((target, function)) = callee else {
            if keywords {
                let short = name.rsplit(':').next().unwrap_or(name);
                return Err(format!(
                    "{short} takes positional arguments only; keyword arguments work with functions declared with fn"
                ));
            }
            return Ok(Vec::new());
        };
        if !keywords && function.defaults.is_empty() {
            return Ok(Vec::new());
        }
        let params: Vec<_> = function.params.iter().map(|(name, _)| &name[..]).collect();
        let before = crate::order::keywords(&params, args);
        let mut defaults = function.defaults.clone();
        for default in defaults.iter_mut().flatten() {
            self.resolve_expr(target, &BTreeSet::new(), default)?;
        }
        *args = compiler::bind_args(name, &function.params, &defaults, std::mem::take(args), 0)?;
        Ok(before)
    }

    fn resolve_expr(&self, module: &str, locals: &BTreeSet<String>, expr: &mut Expr) -> Result<()> {
        if let Expr::Call(name, _) = expr {
            if let Some(key) = name.strip_prefix("$kw:") {
                return Err(format!(
                    "keyword argument {key}=... only goes in a call to a function or method declared with fn"
                ));
            }
        }
        if let Some(value) = self.constant_use(module, locals, expr)? {
            *expr = value;
            return Ok(());
        }
        // `NAMES.index_of(x)` 解析时是带点的调用 `Call("NAMES.index_of")`；`config.TAGS.m()` 也是。
        if let Expr::Call(name, _) = expr {
            if let Some((prefix, method)) = name.rsplit_once('.') {
                let root = prefix.split('.').next().unwrap_or(prefix);
                let target = match prefix.split_once('.') {
                    Some((root, field)) => Expr::Field(root.into(), field.into()),
                    None => Expr::Variable(prefix.to_owned()),
                };
                let method = method.to_owned();
                if !locals.contains(root) {
                    if let Some(value @ (Expr::Text(_) | Expr::Array(_) | Expr::MapLit(_))) =
                        self.constant_use(module, locals, &target)?
                    {
                        let Expr::Call(_, args) = std::mem::replace(expr, Expr::Bool(false)) else {
                            unreachable!("matched above")
                        };
                        *expr = Expr::Chain(Box::new(value), method, args);
                        return self.resolve_expr(module, locals, expr);
                    }
                }
            }
        }
        // `NAMES[1]`、`NAMES.index_of(x)`：接收者是字符串、列表或字典常量时，换成对字面量取下标或调方法
        // （同调用结果上的 `f()[i]`、`f().m()`）。
        if let Expr::Index(path, _)
        | Expr::BorrowIndex(path, _, _, false)
        | Expr::Method(path, _, _)
        | Expr::ElementMethod(path, _, _, _, _) = expr
        {
            let path = path.clone();
            // `xs[i].tags.m()` 这种元素里的字段不改写，照常解析。
            let plain = !matches!(
                expr,
                Expr::ElementMethod(_, _, field, _, _) | Expr::BorrowIndex(_, _, field, _)
                    if !field.is_empty()
            );
            let root = path.split('.').next().unwrap_or(&path);
            if plain && !locals.contains(root) {
                let mut parts = path.split(compiler::DOT_STEP);
                let target = compiler::place_at(parts.next().expect("a name"), &[]);
                if let Some(value @ (Expr::Text(_) | Expr::Array(_) | Expr::MapLit(_))) =
                    self.constant_use(module, locals, &target)?
                {
                    // `GRID[1][0]`：先取第 1 项，再从它里面取第 0 项。
                    let at = |value: Expr, index: &Expr| {
                        Expr::Chain(Box::new(value), "$at".into(), vec![index.clone()])
                    };
                    let element = |index: &Expr| {
                        let (outer, last) = compiler::index_steps(&path, index);
                        let mut value = value.clone();
                        for (step, field) in outer.iter().zip(parts) {
                            value = at(value, step);
                            if !field.is_empty() {
                                let field = format!("$field{field}");
                                value = Expr::Chain(Box::new(value), field, Vec::new());
                            }
                        }
                        at(value, last)
                    };
                    *expr = match std::mem::replace(expr, Expr::Bool(false)) {
                        Expr::Index(_, index) | Expr::BorrowIndex(_, index, _, _) => {
                            element(&index)
                        }
                        Expr::Method(_, method, args) => {
                            Expr::Chain(Box::new(value.clone()), method, args)
                        }
                        Expr::ElementMethod(_, index, _, method, args) => {
                            Expr::Chain(Box::new(element(&index)), method, args)
                        }
                        _ => unreachable!("matched above"),
                    };
                    return self.resolve_expr(module, locals, expr);
                }
            }
        }
        match expr {
            // `f(x)`：f 是局部的函数值。
            Expr::Call(name, args) if !name.contains('.') && locals.contains(name.as_str()) => {
                let mut args = std::mem::take(args);
                for arg in &mut args {
                    self.resolve_expr(module, locals, arg)?;
                }
                *expr = Expr::Apply(name.clone(), args);
            }
            // 不是局部名、也不是常量的 `double`：本模块的函数当值用。
            Expr::Variable(name)
                if !locals.contains(name.as_str())
                    && self.modules[module]
                        .module
                        .functions
                        .contains_key(name.as_str()) =>
            {
                *expr = Expr::FnRef(self.resolve(module, name)?);
            }
            // `key=len`、`key=str.lower`：内置函数和字符串方法当值用。
            Expr::Variable(name)
                if !locals.contains(name.as_str()) && compiler::function_value(name) =>
            {
                *expr = compiler::one_argument(|arg| match name.as_str() {
                    "bool" => crate::desugar::condition(arg),
                    name => Expr::Call(name.to_owned(), vec![arg]),
                });
                return self.resolve_expr(module, locals, expr);
            }
            Expr::Field(owner, method) if owner == "str" && !locals.contains("str") => {
                let method = method.clone();
                *expr = compiler::one_argument(|_| Expr::Method("$arg".into(), method, vec![]));
                return self.resolve_expr(module, locals, expr);
            }
            // `util.double`：导入模块的函数当值用。
            Expr::Field(root, field)
                if !locals.contains(root.as_str())
                    && !field.contains('.')
                    && field.starts_with(|c: char| c.is_lowercase())
                    && self.modules[module]
                        .module
                        .imports
                        .iter()
                        .any(|path| path.rsplit('/').next() == Some(root.as_str()))
                    && self.resolve(module, &format!("{root}.{field}")).is_ok() =>
            {
                *expr = Expr::FnRef(self.resolve(module, &format!("{root}.{field}"))?);
            }
            Expr::Lambda(params, result, body) => {
                for (_, ty) in params.iter_mut() {
                    if let Some(ty) = ty {
                        self.resolve_type(module, ty)?;
                    }
                }
                if let Some(result) = result {
                    self.resolve_type(module, result)?;
                }
                self.resolve_body(module, locals, body)?;
            }
            Expr::Apply(_, args) => {
                for arg in args {
                    self.resolve_expr(module, locals, arg)?;
                }
            }
            Expr::Invoke(callee, args) => {
                self.resolve_expr(module, locals, callee)?;
                for arg in args {
                    self.resolve_expr(module, locals, arg)?;
                }
            }
            Expr::WithTypes(types, inner) => {
                if let [compiler::Type::Record(id)] = types.as_slice() {
                    if let Some(raw) = self.modules[module].module.type_names.get(id).cloned() {
                        if !raw.starts_with("$param:") {
                            let mut probe = compiler::Type::Record(*id);
                            if self.resolve_type(module, &mut probe).is_err() {
                                let target = match raw.split_once('.') {
                                    Some((root, field)) => Expr::Field(root.into(), field.into()),
                                    None => Expr::Variable(raw),
                                };
                                if let Some(index) = self.constant_use(module, locals, &target)? {
                                    if let Expr::Call(name, args) = inner.as_mut() {
                                        *expr = Expr::Invoke(
                                            Box::new(Expr::Index(name.clone(), Box::new(index))),
                                            std::mem::take(args),
                                        );
                                        return self.resolve_expr(module, locals, expr);
                                    }
                                }
                            }
                        }
                    }
                }
                for ty in types {
                    self.resolve_type(module, ty)?;
                }
                self.resolve_expr(module, locals, inner)?;
                crate::order::lifted(expr);
            }
            Expr::Record(name, fields) => {
                let (target, short) = if let Some((alias, short)) = name.split_once('.') {
                    let imports: Vec<_> = self.modules[module]
                        .module
                        .imports
                        .iter()
                        .filter(|p| p.rsplit('/').next() == Some(alias))
                        .collect();
                    if imports.len() != 1 {
                        if self.modules[module]
                            .module
                            .structs
                            .get(alias)
                            .is_some_and(|s| !s.variants.is_empty())
                        {
                            return Err(format!(
                                "type mismatch: {alias}.{short} is an enum variant; pass its values by position, such as {alias}.{short}(1.0)"
                            ));
                        }
                        return Err("missing or ambiguous struct import".into());
                    }
                    (imports[0].as_str(), short)
                } else {
                    // 模块自己没有声明 `Option` 时用内置的。
                    if name == "Option"
                        && !self.modules[module].module.structs.contains_key("Option")
                    {
                        if !fields.is_empty() {
                            return Err("type mismatch: write Option.Some(value) or Option.None to build an Option".into());
                        }
                        *name = compiler::OPTION.into();
                        for (_, value) in fields {
                            self.resolve_expr(module, locals, value)?;
                        }
                        return Ok(());
                    }
                    (module, name.as_str())
                };
                let declaration = self
                    .modules
                    .get(target)
                    .and_then(|m| m.module.structs.get(short))
                    .ok_or_else(|| self.unknown_struct(target, short))?;
                if target != module && !declaration.public {
                    return Err("private struct".into());
                }
                compiler::name_fields(short, declaration, fields)?;
                *name = format!("{target}:{short}");
                for (_, value) in fields.iter_mut() {
                    self.resolve_expr(module, locals, value)?;
                }
                // 没写的字段用声明里的默认值，默认值里的名字按声明它的模块解析。
                for (field, mut value) in compiler::default_fields(declaration, fields) {
                    self.resolve_expr(target, &BTreeSet::new(), &mut value)?;
                    fields.push((field, value));
                }
            }
            // `math.pi` 这类常量：别名指向 std/math 且不是局部变量时，直接换成字面量。
            Expr::Field(root, name)
                if !locals.contains(root.as_str())
                    && self.modules[module]
                        .module
                        .imports
                        .iter()
                        .any(|path| path == "std/math" && root == "math") =>
            {
                let known = crate::math::CONSTANTS.iter().find(|(known, _)| known == name);
                let (_, value) = known.ok_or_else(|| {
                    format!(
                        "unknown variable math.{name}; std/math has the constants pi, e, tau, inf and nan"
                    )
                })?;
                *expr = Expr::Float(*value);
            }
            // `string.digits` 这类常量，同 Python 的 string 模块。
            Expr::Field(root, name)
                if root == "string"
                    && !locals.contains("string")
                    && self.modules[module]
                        .module
                        .imports
                        .iter()
                        .any(|path| path == "std/string") =>
            {
                let constants = crate::strings::CONSTANTS;
                let found = constants.iter().find(|(constant, _)| constant == name);
                *expr = Expr::Text(match found {
                    Some((_, text)) => (*text).to_owned(),
                    None => {
                        let names: Vec<&str> = constants.iter().map(|(name, _)| *name).collect();
                        return Err(format!(
                            "unknown variable string.{name}; std/string has the constants {}",
                            names.join(", ")
                        ));
                    }
                });
            }
            // `Shape.Empty`、`model.Shape.Empty`：没有载荷的枚举变体，写法和字段访问一样。
            Expr::Field(root, field)
                if !locals.contains(root.as_str())
                    && field
                        .rsplit('.')
                        .next()
                        .is_some_and(|v| v.starts_with(char::is_uppercase)) =>
            {
                let full = format!("{root}.{field}");
                let (path, variant) = full.rsplit_once('.').expect("field path");
                let mut constructor = Expr::Record(path.to_owned(), Vec::new());
                if self.resolve_expr(module, locals, &mut constructor).is_ok() {
                    if let Expr::Record(qualified, _) = constructor {
                        *expr = Expr::Variant(qualified, variant.to_owned(), Vec::new());
                    }
                }
            }
            // `f64(n)`、`i64(x)`：数值转换，不需要导入。
            Expr::Call(name, args) if matches!(name.as_str(), "f64" | "i64") => {
                *name = format!("std/core:{name}");
                for arg in args {
                    self.resolve_expr(module, locals, arg)?;
                }
            }
            // `b"..."` 字面量：解析器已把字节写成十六进制文本。
            Expr::Call(name, _) if name == "$bytes" => {
                *name = "std/core:bytes_literal".into();
            }
            // `assert` 展开出的报错调用：报错前面补上模块文件路径。
            Expr::Call(name, _) if name == compiler::FROM_KEYS => {
                return Err("dict.fromkeys(keys) gives every key the value None, and None has no type here; give a value, such as dict.fromkeys(keys, 0), or write list(dict.fromkeys(xs)) to drop duplicates".into())
            }
            Expr::Call(name, args) if name == "$assert" => {
                *name = "std/core:assert_failed".into();
                if let Some(Expr::Format(parts)) = args.first_mut() {
                    let path = self.modules[module].path.display().to_string();
                    parts.insert(0, Expr::Text(path));
                }
                for arg in args {
                    self.resolve_expr(module, locals, arg)?;
                }
            }
            // `sorted(xs, key=f, reverse=True)`、`min(xs, key=f)`：Python 的关键字实参，改写成
            // std/_sort 的泛型函数（compiler::keyed_call；add_std_sources 已加载它）。本模块自己
            // 定义了同名函数时用自己的。列表是局部变量或它的字段、元素时借用，不移动。
            Expr::Call(name, args)
                if matches!(name.as_str(), "sorted" | "min" | "max")
                    && args.iter().any(|arg| compiler::keyword_arg(arg).is_some())
                    && self.resolve(module, name).is_err() =>
            {
                if args
                    .first()
                    .is_none_or(|arg| compiler::keyword_arg(arg).is_some())
                {
                    return Err(compiler::keyed_usage(name));
                }
                let list = args.remove(0);
                let mut call =
                    compiler::keyed_call(name, list, args).expect("keyword arguments")?;
                let Expr::Call(_, parts) = &mut call else {
                    unreachable!("keyed call")
                };
                for part in parts.iter_mut() {
                    self.resolve_expr(module, locals, part)?;
                }
                let local = |path: &str| locals.contains(path.split('.').next().unwrap_or(path));
                parts[0] = match std::mem::replace(&mut parts[0], Expr::Bool(false)) {
                    Expr::Variable(path) if local(&path) => Expr::Borrow(path, false),
                    Expr::Field(root, field) if local(&root) => {
                        Expr::Borrow(format!("{root}.{field}"), false)
                    }
                    Expr::Index(path, index) if local(&path) => {
                        Expr::BorrowIndex(path, index, String::new(), false)
                    }
                    Expr::IndexField(path, index, field) if local(&path) => {
                        Expr::BorrowIndex(path, index, field, false)
                    }
                    other => other,
                };
                *expr = call;
            }
            // `round(x, 2)`、`divmod(a, b)`、`pow(a, b, m)`、`hex(n)`、`int("ff", 16)`：先按 Python 的
            // 参数名归位，再按实参个数选内建函数；整数还是小数由 `overload` 和 desugar 看类型决定。
            Expr::Call(name, args)
                if compiler::NUMBER_BUILTINS
                    .iter()
                    .any(|(known, count, ..)| known == name && *count == args.len())
                    && self.resolve(module, name).is_err() =>
            {
                let (_, _, params, target) = compiler::NUMBER_BUILTINS
                    .iter()
                    .find(|(known, count, ..)| known == name && *count == args.len())
                    .expect("guarded");
                compiler::bind_builtin(name, args, params)?;
                for arg in args.iter_mut() {
                    self.resolve_expr(module, locals, arg)?;
                }
                *name = (*target).to_owned();
            }
            // 实参个数不对：说出正确的写法，而不是“未知的函数 round”。
            Expr::Call(name, args)
                if compiler::builtin_usage(name, args.len()).is_some()
                    && self.resolve(module, name).is_err() =>
            {
                return Err(compiler::builtin_usage(name, args.len()).unwrap_or_default());
            }
            // `max(a, b, c)`：两个两个地比，相等时留下前面的，同 Python。
            Expr::Call(name, args)
                if matches!(name.as_str(), "min" | "max")
                    && args.len() > 2
                    && args.iter().all(|arg| compiler::keyword_arg(arg).is_none())
                    && self.resolve(module, name).is_err() =>
            {
                let last = args.pop().expect("three or more");
                let rest = Expr::Call(name.clone(), std::mem::take(args));
                *args = vec![rest, last];
                self.resolve_expr(module, locals, expr)?;
            }
            // Python 的内置函数：`len(x)` 是 `x.len()`，`str(x)` 是 `"{x}"`，`sum(xs)`、`sorted(xs)`、
            // 只给一个列表的 `min(xs)`/`max(xs)` 是列表方法。本模块自己定义了同名函数时用自己的。
            Expr::Call(name, args)
                if (args.len() == 1
                    && matches!(
                        name.as_str(),
                        "len" | "str" | "sum" | "sorted" | "min" | "max"
                    )
                    || args.len() == 2 && name == "sum")
                    && self.resolve(module, name).is_err() =>
            {
                let mut method = name.clone();
                if args.len() == 2 {
                    compiler::bind_builtin(name, args, &["iterable", "start"])?;
                    method = compiler::SUM_FROM.to_owned();
                }
                let mut arg = args.remove(0);
                self.resolve_expr(module, locals, &mut arg)?;
                self.resolve_args(module, locals, args)?;
                let args = std::mem::take(args);
                *expr = match (method.as_str(), arg) {
                    ("str", arg) => Expr::Format(vec![arg]),
                    (_, Expr::Variable(local)) if locals.contains(&local) => {
                        Expr::Method(local, method, args)
                    }
                    (_, Expr::Field(local, field)) if locals.contains(&local) => {
                        Expr::Method(format!("{local}.{field}"), method, args)
                    }
                    // `len(rows[0])`、`sum(items[i].vals)`：同 `rows[0].len()`，借用元素而不是把内层
                    // 容器取出来（取出来会报 cannot move a list out of rows[..]）。
                    (_, Expr::Index(path, index))
                        if locals.contains(path.split('.').next().unwrap_or(&path)) =>
                    {
                        Expr::ElementMethod(path, index, String::new(), method, args)
                    }
                    (_, Expr::IndexField(path, index, field))
                        if locals.contains(path.split('.').next().unwrap_or(&path)) =>
                    {
                        Expr::ElementMethod(path, index, field, method, args)
                    }
                    (_, arg) => Expr::Chain(Box::new(arg), method, args),
                };
            }
            // `abs`/`min`/`max`/`copy`/`int`/`float`/`input`/`chr`/`ord`：全局内建函数；本模块自己定义了同名函数时用自己的。
            Expr::Call(name, args)
                if matches!(
                    name.as_str(),
                    "abs"
                        | "min"
                        | "max"
                        | "copy"
                        | "int"
                        | "float"
                        | "input"
                        | "chr"
                        | "ord"
                        | "$pow"
                        | "$copy"
                        | "$min"
                        | "$range_count"
                        | "$in_range"
                ) && self.resolve(module, name).is_err() =>
            {
                // `ord("a")`：编译期就能算出来，在循环里和写 97 一样快。
                if name.as_str() == "ord" {
                    if let Some(value) = compiler::code_point(args) {
                        *expr = value;
                        return Ok(());
                    }
                }
                // `input()` 和 Python 一样可以不带提示。
                if name.as_str() == "input" && args.is_empty() {
                    args.push(Expr::Text(String::new()));
                }
                *name = format!("std/core:{}", name.trim_start_matches('$'));
                for arg in args.iter_mut() {
                    self.resolve_expr(module, locals, arg)?;
                    // `copy(p)` 与 `copy(&p)` 相同：局部变量、字段与元素按只读借用传。
                    if name.as_str() == crate::compiler::COPY {
                        let local = match arg {
                            Expr::Variable(root)
                            | Expr::Field(root, _)
                            | Expr::Index(root, _)
                            | Expr::IndexField(root, _, _) => {
                                locals.contains(root.split('.').next().unwrap_or(root))
                            }
                            _ => false,
                        };
                        if let Some(borrow) = crate::compiler::auto_borrow(arg).filter(|_| local) {
                            *arg = borrow;
                        }
                    }
                }
            }
            // `print(..., end="")` 改写成的内置调用：名字已经是链接名，只解析实参。用户的代码
            // 写不出带 `/` 和 `:` 的名字，所以不会和用户的函数混淆。
            Expr::Call(name, args)
                if name == crate::compiler::PRINT_WRITE
                    || name == crate::compiler::EMIT
                    || name == crate::desugar::SEQUENCE
                    || name == crate::desugar::REBIND
                    || name == crate::order::TOGETHER
                    || name == crate::order::KEPT =>
            {
                self.resolve_args(module, locals, args)?;
            }
            Expr::Call(name, args) => {
                if matches!(
                    name.as_str(),
                    "string.byte_len" | "string.char_len" | "string.equal"
                ) && self.modules[module]
                    .module
                    .imports
                    .iter()
                    .any(|p| p == "std/string")
                {
                    if self.modules[module]
                        .module
                        .imports
                        .iter()
                        .filter(|p| p.rsplit('/').next() == Some("string"))
                        .count()
                        != 1
                    {
                        return Err("ambiguous string import".into());
                    }
                    let equal = name == "string.equal";
                    let count = if equal { 2 } else { 1 };
                    if args.len() != count {
                        return Err(format!(
                            "{name} requires {count} borrowed string argument(s)"
                        ));
                    }
                    for arg in args.iter_mut() {
                        self.resolve_expr(module, locals, arg)?;
                    }
                    let left = Box::new(args.remove(0));
                    *expr = if equal {
                        Expr::StringEqual(left, Box::new(args.remove(0)))
                    } else if name == "string.byte_len" {
                        Expr::ByteLen(left)
                    } else {
                        Expr::CharLen(left)
                    };
                    return Ok(());
                }
                // `a.b(...)`：`a` 是本函数声明过的局部名（且不是导入别名）就是方法调用，交给检查器
                // 按接收者类型处理；否则是模块调用，拼错的模块名照旧报缺少导入。
                if let Some((receiver, method)) = name.rsplit_once('.') {
                    let root = receiver.split('.').next().unwrap_or(receiver);
                    let own = &self.modules[module].module;
                    let imported = own.imports.iter().any(|path| {
                        path.rsplit('/').next() == Some(root) && !own.automatic.contains(path)
                    });
                    // 局部变量与标准库模块同名（`path: &string`）时是方法调用；写了 `use` 才算模块调用。
                    if locals.contains(root) && (receiver.contains('.') || !imported) {
                        let mut args = std::mem::take(args);
                        self.resolve_args(module, locals, &mut args)?;
                        *expr = Expr::Method(receiver.to_owned(), method.to_owned(), args);
                        return Ok(());
                    }
                }
                *name = self.resolve(module, name)?;
                self.resolve_args(module, locals, args)?;
                if let Some(call) = crate::math::arranged(name, args)? {
                    *expr = call;
                    return Ok(());
                }
                let before = self.bind_call(name, args)?;
                if !before.is_empty() {
                    let call = std::mem::replace(expr, Expr::Bool(false));
                    *expr = crate::order::ordered(before, call);
                }
            }
            Expr::Method(_, _, args) => self.resolve_args(module, locals, args)?,
            Expr::ElementMethod(_, index, _, _, args) | Expr::Chain(index, _, args) => {
                self.resolve_expr(module, locals, index)?;
                self.resolve_args(module, locals, args)?;
            }
            Expr::BorrowIndex(_, index, _, _) | Expr::IndexField(_, index, _) => {
                self.resolve_expr(module, locals, index)?
            }
            Expr::MapLit(entries) => {
                for (key, value) in entries {
                    self.resolve_expr(module, locals, key)?;
                    self.resolve_expr(module, locals, value)?;
                }
            }
            Expr::SetLit(items) => {
                for item in items {
                    self.resolve_expr(module, locals, item)?;
                }
            }
            Expr::Format(segments) => {
                for segment in segments {
                    self.resolve_expr(module, locals, segment)?;
                }
            }
            // `{self.q().twice():03}`：带格式说明的插值里也有要解析的调用。
            Expr::Formatted(inner, _) => self.resolve_expr(module, locals, inner)?,
            Expr::If(condition, yes, no) => {
                self.resolve_expr(module, locals, condition)?;
                self.resolve_expr(module, locals, yes)?;
                self.resolve_expr(module, locals, no)?;
            }
            // 枚举名按结构体名解析成限定名。
            Expr::Variant(name, variant, args) => {
                let mut constructor = Expr::Record(name.clone(), Vec::new());
                match self.resolve_expr(module, locals, &mut constructor) {
                    Ok(()) => {
                        if let Expr::Record(qualified, _) = constructor {
                            *name = qualified;
                        }
                    }
                    // `model.Point(1, 2)`：别的模块里的结构体，写法和枚举的变体一样。
                    Err(error) => {
                        let path = format!("{name}.{variant}");
                        let known = self
                            .resolve_expr(
                                module,
                                locals,
                                &mut Expr::Record(path.clone(), Vec::new()),
                            )
                            .is_ok();
                        if !known {
                            return Err(error);
                        }
                        let fields = std::mem::take(args)
                            .into_iter()
                            .enumerate()
                            .map(|(i, value)| (format!("${i}"), value))
                            .collect();
                        *expr = Expr::Record(path, fields);
                        return self.resolve_expr(module, locals, expr);
                    }
                }
                for arg in args {
                    self.resolve_expr(module, locals, arg)?;
                }
            }
            Expr::Match(scrutinee, arms) => {
                self.resolve_expr(module, locals, scrutinee)?;
                for (_, value) in arms {
                    self.resolve_expr(module, locals, value)?;
                }
            }
            Expr::Unary(_, value)
            | Expr::ByteLen(value)
            | Expr::CharLen(value) => self.resolve_expr(module, locals, value)?,
            Expr::Try(value) => {
                self.resolve_expr(module, locals, value)?;
                crate::order::lifted(expr);
            }
            Expr::Catch(inner, _, block) => {
                self.resolve_expr(module, locals, inner)?;
                self.resolve_body(module, locals, block)?;
                crate::order::lifted(expr);
            }
            Expr::Collect(_, _, block) => self.resolve_body(module, locals, block)?,
            Expr::Array(values) | Expr::Tuple(values) => {
                for value in values {
                    self.resolve_expr(module, locals, value)?;
                }
            }
            Expr::Index(_, index) => self.resolve_expr(module, locals, index)?,
            Expr::Binary(_, left, right) | Expr::StringEqual(left, right) => {
                self.resolve_expr(module, locals, left)?;
                self.resolve_expr(module, locals, right)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn key(
        &self,
        id: &str,
        keys: &mut BTreeMap<String, String>,
        visiting: &mut BTreeSet<String>,
    ) -> Result<String> {
        if let Some(key) = keys.get(id) {
            return Ok(key.clone());
        }
        if !visiting.insert(id.into()) {
            return Err(format!("cyclic module dependency at {id}"));
        }
        let input = &self.modules[id];
        let mut parts = vec![
            VERSION.as_bytes().to_vec(),
            env::consts::OS.as_bytes().to_vec(),
            env::consts::ARCH.as_bytes().to_vec(),
            input.source.as_bytes().to_vec(),
        ];
        for dependency in &input.module.imports {
            parts.push(dependency.as_bytes().to_vec());
            if !dependency.starts_with("std/") {
                parts.push(self.key(dependency, keys, visiting)?.into_bytes());
            }
        }
        let key = hash(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>());
        visiting.remove(id);
        keys.insert(id.into(), key.clone());
        Ok(key)
    }

    pub fn build(&self, cache: &Path) -> Result<PathBuf> {
        self.build_with(cache, &[])
    }

    /// `zam test`：编出测试程序，每个测试单独起一个进程运行（一个测试崩溃不影响其他），
    /// 打印每个测试的结果与失败输出。返回失败的个数。
    pub fn test(&self, cache: &Path, filter: Option<&str>) -> Result<usize> {
        let tests = self.tests()?;
        let label = |test: &str| {
            let (module, name) = test.split_once(':').expect("qualified test name");
            if module == self.entry {
                name.to_owned()
            } else {
                format!("{}.{name}", module.replace('/', "."))
            }
        };
        let selected: Vec<&String> = tests
            .iter()
            .filter(|test| filter.is_none_or(|filter| label(test).contains(filter)))
            .collect();
        if selected.is_empty() {
            println!("no tests found; name test functions test_..., such as fn test_add():");
            return Ok(0);
        }
        let artifact = self.build_with(cache, &tests)?;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results = std::sync::Mutex::new(vec![None; selected.len()]);
        std::thread::scope(|scope| {
            for _ in 0..jobs().min(selected.len()) {
                scope.spawn(|| loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(test) = selected.get(index) else {
                        break;
                    };
                    let result = run_test(&artifact, test);
                    results.lock().expect("test results")[index] = Some(result);
                });
            }
        });
        let results = results.into_inner().expect("test results");
        let mut failures = Vec::new();
        for (test, result) in selected.iter().zip(results) {
            let (passed, output) = result.expect("every test ran");
            println!(
                "test {} ... {}",
                label(test),
                if passed { "ok" } else { "FAILED" }
            );
            if !passed {
                failures.push((label(test), output));
            }
        }
        for (name, output) in &failures {
            println!("\n---- {name} ----\n{}", output.trim_end());
        }
        println!(
            "\ntest result: {}. {} passed; {} failed",
            if failures.is_empty() { "ok" } else { "FAILED" },
            selected.len() - failures.len(),
            failures.len()
        );
        Ok(failures.len())
    }

    fn build_with(&self, cache: &Path, tests: &[String]) -> Result<PathBuf> {
        if self.library && tests.is_empty() {
            return Err(format!(
                "{} is a library: zam.toml has no entry, so there is no program to build or run; use zam check or zam test, or add entry = \"src/main.zm\" under [project]",
                self.name
            ));
        }
        let build_started = Instant::now();
        let check_started = Instant::now();
        let linked = self.check_with(!tests.is_empty())?;
        let check_ms = check_started.elapsed().as_secs_f64() * 1000.0;
        let key_started = Instant::now();
        let mut keys = BTreeMap::new();
        for id in self.modules.keys() {
            self.key(id, &mut keys, &mut BTreeSet::new())?;
        }
        let key_ms = key_started.elapsed().as_secs_f64() * 1000.0;
        for (id, input) in &self.modules {
            let bytes = compiler::encode(&input.module);
            let path = cache.join(format!("{}.zmo", keys[id]));
            let hit = match fs::read(&path) {
                Ok(existing) => {
                    if existing != bytes {
                        return Err(format!("corrupt cache entry {}", path.display()));
                    }
                    true
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    atomic_write(&path, &bytes)?;
                    false
                }
                Err(e) => return Err(e.to_string()),
            };
            // ponytail: 进度走 stderr，stdout 留给程序输出与 --json 的机器可读结果。
            eprintln!(
                "CACHE {} {:.12} {id}",
                if hit { "HIT" } else { "MISS" },
                keys[id]
            );
        }
        let object_prepare_started = Instant::now();
        let (tool, identity) = native::tool()?;
        let entry = format!("{}:main", self.entry);
        // `[native] headers`：用到 extern fn 或 C 句柄的模块包含它们，编译时带上各个 include 目录，
        // 缓存键里加上这些目录里头文件的摘要。
        // 项目与依赖包的 [native]，再加上用到 std/net 时的 Mbed TLS。
        let mut natives = self.native.clone();
        if self.modules.contains_key("std/net") {
            let (dir, sources) = mbedtls_sources()?;
            natives.push((
                dir,
                package::Native {
                    sources,
                    include: vec![
                        PathBuf::from("zamconfig"),
                        PathBuf::from("include"),
                        PathBuf::from("library"),
                    ],
                    headers: Vec::new(),
                    libraries: if cfg!(windows) {
                        vec!["bcrypt".into(), "crypt32".into()]
                    } else {
                        vec!["pthread".into()]
                    },
                    library_paths: Vec::new(),
                    ..Default::default()
                },
            ));
        }
        if self.modules.contains_key("std/ui") {
            natives.push(libui_native(native::uses_msvc(&tool))?);
        }
        if self.modules.contains_key("std/sqlite") {
            natives.push(sqlite_native()?);
        }
        // std/thread 在 Windows 之外用 pthread。
        if self.modules.contains_key("std/thread") && !cfg!(windows) {
            natives.push((
                cache_dir(),
                package::Native {
                    sources: Vec::new(),
                    include: Vec::new(),
                    headers: Vec::new(),
                    libraries: vec!["pthread".into()],
                    library_paths: Vec::new(),
                    ..Default::default()
                },
            ));
        }
        let headers: Vec<String> = natives
            .iter()
            .flat_map(|(_, settings)| settings.headers.iter().cloned())
            .collect();
        let header_dirs: Vec<PathBuf> = natives
            .iter()
            .flat_map(|(root, settings)| {
                settings
                    .include
                    .iter()
                    .map(|dir| std::path::absolute(root.join(dir)).unwrap_or(root.join(dir)))
                    .collect::<Vec<_>>()
            })
            .collect();
        let header_text = if headers.is_empty() {
            String::new()
        } else {
            header_digest(&header_dirs)?
        };
        let (headers, header_dirs, header_text) = (&headers, &header_dirs, &header_text);
        // ponytail: 两段式。先把所有模块并行「生成 C + 查缓存」（每模块 3–8ms，忽略不计），
        // 再把 MISS 交给有界工作队列编译。已命中的模块不占编译位，空闲线程立即
        // 领取下一个 MISS，不再等待整批中最慢的模块。
        // 每个 MISS 仍然在自己的 `cl` 里编 `program.c`，对象字节不变。
        // 并发度按内存封顶（每个编译器约 30–60 MB，DESIGN §8 要求构建峰值 < 200 MB），
        // 需要调就设 ZAMAK_JOBS。
        let jobs = jobs();
        let mut slots: Vec<Option<(String, Vec<u8>)>> = Vec::with_capacity(self.modules.len());
        let mut misses: Vec<(usize, String, String)> = Vec::new();
        let mut object_ms = 0.0;
        for chunk in self.modules.keys().collect::<Vec<_>>().chunks(jobs) {
            let object_started = Instant::now();
            let results = std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|id| {
                        let (linked, entry, identity) = (&linked, &entry, &identity);
                        // 生成 C 也沿语法树递归，用和主线程一样大的栈。
                        std::thread::Builder::new()
                            .stack_size(STACK)
                            .spawn_scoped(
                                scope,
                                move || -> Result<(String, String, Option<Vec<u8>>)> {
                                    let source =
                                        native::generate_with(linked, entry, id, tests, headers);
                                    // 调试生成的 C：`ZAMAK_DUMP_C=<目录>` 时把每个模块的 C 源码写出来。
                                    if let Some(dir) = env::var_os("ZAMAK_DUMP_C") {
                                        let name = id.replace(['/', ':'], "_");
                                        let _ = fs::create_dir_all(&dir);
                                        let _ = fs::write(
                                            Path::new(&dir).join(format!("{name}.c")),
                                            &source,
                                        );
                                    }
                                    let key = hash(&[
                                        VERSION.as_bytes(),
                                        source.as_bytes(),
                                        header_text.as_bytes(),
                                        identity.as_bytes(),
                                        native::OPTIONS.as_bytes(),
                                        env::consts::OS.as_bytes(),
                                        env::consts::ARCH.as_bytes(),
                                    ]);
                                    let bytes = cached(cache, &key, "obj")?;
                                    eprintln!(
                                        "OBJECT {} {:.12} {id}",
                                        if bytes.is_some() { "HIT" } else { "MISS" },
                                        key
                                    );
                                    Ok((key, source, bytes))
                                },
                            )
                            .expect("start a build thread")
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| {
                        handle
                            .join()
                            .unwrap_or_else(|_| Err("worker panicked".into()))
                    })
                    .collect::<Vec<Result<(String, String, Option<Vec<u8>>)>>>()
            });
            object_ms += object_started.elapsed().as_secs_f64() * 1000.0;
            for result in results {
                let (key, source, bytes) = result?;
                let slot = slots.len();
                match bytes {
                    Some(bytes) => slots.push(Some((key, bytes))),
                    None => {
                        slots.push(None);
                        misses.push((slot, key, source));
                    }
                }
            }
        }
        // 完成一个模块就领取下一个，避免每批等待最慢的编译进程。
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..jobs.min(misses.len()))
                .map(|_| {
                    let (misses, next, tool) = (&misses, &next, &tool);
                    scope.spawn(move || -> Result<Vec<(usize, String, Vec<u8>)>> {
                        let mut completed = Vec::new();
                        loop {
                            let index = next.fetch_add(1, Ordering::Relaxed);
                            let Some((slot, key, source)) = misses.get(index) else {
                                break;
                            };
                            let (bytes, _) = native_cached(cache, key, "obj", |scratch| {
                                if header_dirs.is_empty() {
                                    native::compile(tool, scratch, source)
                                } else {
                                    native::compile_with(tool, scratch, source, header_dirs)
                                }
                            })?;
                            completed.push((*slot, key.clone(), bytes));
                        }
                        Ok(completed)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("worker panicked".into()))
                })
                .collect::<Vec<_>>()
        });
        for result in results {
            for (slot, key, bytes) in result? {
                slots[slot] = Some((key, bytes));
            }
        }
        let object_prepare_ms = object_prepare_started.elapsed().as_secs_f64() * 1000.0;
        let mut objects = Vec::with_capacity(slots.len());
        let mut object_keys = Vec::with_capacity(slots.len());
        for slot in slots {
            let (key, bytes) = slot.ok_or("native cache entry was not produced")?;
            object_keys.push(key);
            objects.push(bytes);
        }
        // `[native]` 的 C 源码：各自编成目标文件，按源码与头文件的内容缓存。
        // 先算好每个文件的缓存键，再像上面一样用工作队列并行编译（Mbed TLS 有一百多个文件）。
        let mut libraries = Vec::new();
        let mut library_paths = Vec::new();
        // 每个源文件：（缓存键, 路径, 内容, 头文件目录, 语言, 额外编译参数）。
        type Source = (
            String,
            PathBuf,
            Vec<u8>,
            Vec<PathBuf>,
            native::Language,
            Vec<String>,
        );
        let mut sources: Vec<Source> = Vec::new();
        let mut link_args: Vec<String> = Vec::new();
        for (root, settings) in &natives {
            // 编译在缓存的临时目录里进行，路径都换成绝对路径。
            let absolute = |path: PathBuf| std::path::absolute(&path).unwrap_or(path);
            let includes: Vec<PathBuf> = settings
                .include
                .iter()
                .map(|dir| absolute(root.join(dir)))
                .collect();
            let headers = header_digest(&includes)?;
            for source in &settings.sources {
                let path = root.join(source);
                let text = fs::read(&path)
                    .map_err(|e| format!("native source {}: {e}", path.display()))?;
                let language = native::Language::of(source).ok_or_else(|| {
                    format!(
                        "native source {}: zam compiles .c, .cpp, .cc, .cxx and .m files",
                        path.display()
                    )
                })?;
                let mut dirs = vec![absolute(path.parent().unwrap_or(root).to_owned())];
                dirs.extend(includes.iter().cloned());
                let settings_text = format!("{language:?}\n{:?}", settings.flags);
                let key = hash(&[
                    VERSION.as_bytes(),
                    b"native source",
                    &text,
                    headers.as_bytes(),
                    settings_text.as_bytes(),
                    identity.as_bytes(),
                    native::OPTIONS.as_bytes(),
                    env::consts::OS.as_bytes(),
                    env::consts::ARCH.as_bytes(),
                ]);
                sources.push((
                    key,
                    source.clone(),
                    text,
                    dirs,
                    language,
                    settings.flags.clone(),
                ));
            }
            link_args.extend(settings.link_args.iter().cloned());
            libraries.extend(settings.libraries.iter().cloned());
            library_paths.extend(
                settings
                    .library_paths
                    .iter()
                    .map(|dir| absolute(root.join(dir))),
            );
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..jobs.min(sources.len()))
                .map(|_| {
                    let (sources, next, tool) = (&sources, &next, &tool);
                    scope.spawn(move || -> Result<Vec<(usize, Vec<u8>)>> {
                        let mut completed = Vec::new();
                        loop {
                            let index = next.fetch_add(1, Ordering::Relaxed);
                            let Some((key, source, text, dirs, language, flags)) =
                                sources.get(index)
                            else {
                                break;
                            };
                            let (bytes, hit) = native_cached(cache, key, "obj", |scratch| {
                                native::compile_source(
                                    tool,
                                    scratch,
                                    &String::from_utf8_lossy(text),
                                    dirs,
                                    *language,
                                    flags,
                                )
                            })?;
                            eprintln!(
                                "OBJECT {} {:.12} {}",
                                if hit { "HIT" } else { "MISS" },
                                key,
                                source.display()
                            );
                            completed.push((index, bytes));
                        }
                        Ok(completed)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("worker panicked".into()))
                })
                .collect::<Vec<_>>()
        });
        let mut compiled: Vec<Option<Vec<u8>>> = vec![None; sources.len()];
        for result in results {
            for (index, bytes) in result? {
                compiled[index] = Some(bytes);
            }
        }
        let cpp = sources
            .iter()
            .any(|(_, _, _, _, language, _)| *language == native::Language::Cpp);
        for ((key, _, _, _, _, _), bytes) in sources.into_iter().zip(compiled) {
            object_keys.push(key);
            objects.push(bytes.ok_or("native cache entry was not produced")?);
        }
        // `[app]` 只用在最终的程序上（测试程序保持控制台），而且只在 Windows 上生效。
        let (mut gui, mut icon) = (false, None);
        if tests.is_empty() && (self.app.noconsole || self.app.icon.is_some()) {
            if cfg!(windows) {
                gui = self.app.noconsole;
                icon = self.app.icon.as_deref().map(read_icon).transpose()?;
            } else {
                eprintln!("NOTE --noconsole and --icon only apply on Windows; ignored here");
            }
        }
        let link_settings = format!(
            "{libraries:?}\n{library_paths:?}\n{link_args:?}\n{cpp}\n{gui}\n{}",
            hash(&[icon.as_deref().unwrap_or_default()])
        );
        let app_key = hash(&[
            VERSION.as_bytes(),
            object_keys.join("\n").as_bytes(),
            identity.as_bytes(),
            native::OPTIONS.as_bytes(),
            link_settings.as_bytes(),
        ]);
        let link_started = Instant::now();
        let (bytes, hit) = native_cached(cache, &app_key, "exe", |scratch| {
            native::link_with(
                &tool,
                scratch,
                &objects,
                &libraries,
                &library_paths,
                &link_args,
                cpp,
                gui,
                icon.as_deref(),
            )
        })?;
        let link_ms = link_started.elapsed().as_secs_f64() * 1000.0;
        eprintln!("LINK {} {:.12}", if hit { "HIT" } else { "MISS" }, app_key);
        eprintln!(
            "TIMING check_ms={check_ms:.3} key_ms={key_ms:.3} object_ms={object_ms:.3} object_prepare_ms={object_prepare_ms:.3} link_ms={link_ms:.3} total_ms={:.3}",
            build_started.elapsed().as_secs_f64() * 1000.0
        );
        let suffix = if cfg!(windows) { ".exe" } else { "" };
        let artifact = self.root.join("build").join(format!(
            "{}-{}{app_key}{suffix}",
            self.name,
            if tests.is_empty() { "" } else { "test-" }
        ));
        atomic_write(&artifact, &bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&artifact, fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        eprintln!("OUTPUT {}", artifact.display());
        Ok(artifact)
    }
}

/// 运行一个测试：（是否通过, 合并后的 stdout 与 stderr）。超过 60 秒算失败并结束进程。
fn run_test(artifact: &Path, test: &str) -> (bool, String) {
    use std::io::Read;
    let child = std::process::Command::new(artifact)
        .arg(test)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => return (false, format!("cannot start the test program: {error}")),
    };
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let out = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = stdout.read_to_end(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = stderr.read_to_end(&mut text);
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed().as_secs() >= 60 => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)),
            Err(_) => break None,
        }
    };
    let mut output = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    output.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    match status {
        Some(status) if status.success() => (true, output),
        Some(status) => {
            output.push_str(&format!("(exit status {})", status.code().unwrap_or(-1)));
            (false, output)
        }
        None => {
            output.push_str("(timed out after 60 seconds)");
            (false, output)
        }
    }
}

/// 头文件目录里所有 `.h` 文件（递归）的内容摘要：头文件改了，用到它的 C 源码要重新编译。
fn header_digest(dirs: &[PathBuf]) -> Result<String> {
    fn walk(dir: &Path, base: &Path, parts: &mut Vec<Vec<u8>>) -> Result<()> {
        let Ok(items) = fs::read_dir(dir) else {
            return Ok(());
        };
        let mut items: Vec<_> = items.filter_map(|item| item.ok()).collect();
        items.sort_by_key(|item| item.file_name());
        for item in items {
            let path = item.path();
            if path.is_dir() {
                walk(&path, base, parts)?;
            } else if path.extension().is_some_and(|ext| ext == "h") {
                let name = path.strip_prefix(base).unwrap_or(&path);
                parts.push(name.to_string_lossy().replace('\\', "/").into_bytes());
                parts.push(fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
            }
        }
        Ok(())
    }
    let mut parts = Vec::new();
    for dir in dirs {
        walk(dir, dir, &mut parts)?;
    }
    Ok(hash(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>()))
}

/// 并行编译的并发度：默认取可用核数，内存封顶 8；`ZAMAK_JOBS=1` 可关掉并行。
fn jobs() -> usize {
    env::var("ZAMAK_JOBS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        // 留一个核给正在用的其他程序（同时编译太多会让桌面卡顿），最多 8 个。
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(1, std::num::NonZeroUsize::get)
                .saturating_sub(1)
                .clamp(1, 8)
        })
}

/// 只查缓存，不编译：命中要校验 sha256，字节对不上就是坏条目，缺失则返回 `None`。
fn cached(cache: &Path, key: &str, extension: &str) -> Result<Option<Vec<u8>>> {
    let path = cache.join(format!("{key}.{extension}"));
    match fs::read(&path) {
        Ok(bytes) => {
            let checksum = cache.join(format!("{key}.{extension}.sha256"));
            let expected = fs::read_to_string(&checksum)
                .map_err(|e| format!("missing native cache checksum: {e}"))?;
            if hash(&[&bytes]) != expected {
                return Err(format!("corrupt cache entry {}", path.display()));
            }
            Ok(Some(bytes))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn native_cached(
    cache: &Path,
    key: &str,
    extension: &str,
    build: impl FnOnce(&Path) -> Result<Vec<u8>>,
) -> Result<(Vec<u8>, bool)> {
    if let Some(bytes) = cached(cache, key, extension)? {
        return Ok((bytes, true));
    }
    let checksum = cache.join(format!("{key}.{extension}.sha256"));
    let path = cache.join(format!("{key}.{extension}"));
    let scratch = cache.join(format!(
        ".native-{}-{}",
        std::process::id(),
        TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
    let result = build(&scratch);
    let cleanup = fs::remove_dir_all(&scratch);
    let bytes = result?;
    cleanup.map_err(|e| e.to_string())?;
    let digest = hash(&[&bytes]);
    if atomic_write_if_absent(&checksum, digest.as_bytes())? {
        atomic_write(&path, &bytes)?;
        return Ok((bytes, false));
    }
    let existing = fs::read(&checksum).map_err(|e| e.to_string())?;
    if existing == digest.as_bytes() {
        atomic_write(&path, &bytes)?;
        return Ok((bytes, false));
    }
    // 另一个进程已经在并发写同一缓存键：等它落盘后通过 `cached` 校验整对条目是否自洽。
    for _ in 0..100 {
        if let Some(canonical) = cached(cache, key, extension)? {
            return Ok((canonical, true));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Err(format!("corrupt cache entry {}", checksum.display()))
}

/// 函数里声明过的所有局部名（`let`、循环变量、`catch` 绑定），不论作用域；方法调用的
/// 接收者只能是其中之一，作用域与有效性由检查器负责。
pub fn declared(body: &Block, names: &mut BTreeSet<String>) {
    fn expr(value: &Expr, names: &mut BTreeSet<String>) {
        match value {
            Expr::Lambda(params, _, body) => {
                names.extend(params.iter().map(|(name, _)| name.clone()));
                declared(body, names);
            }
            Expr::Apply(_, values) => values.iter().for_each(|value| expr(value, names)),
            Expr::Invoke(callee, values) => {
                expr(callee, names);
                values.iter().for_each(|value| expr(value, names));
            }
            Expr::WithTypes(_, inner) => expr(inner, names),
            Expr::Collect(_, name, block) => {
                names.insert(name.clone());
                declared(block, names);
            }
            Expr::Catch(inner, binding, block) => {
                names.insert(binding.clone());
                declared(block, names);
                expr(inner, names);
            }
            Expr::Call(_, values)
            | Expr::Method(_, _, values)
            | Expr::Array(values)
            | Expr::Tuple(values)
            | Expr::Format(values) => values.iter().for_each(|value| expr(value, names)),
            Expr::Record(_, fields) => fields.iter().for_each(|(_, value)| expr(value, names)),
            Expr::ElementMethod(_, index, _, _, values) | Expr::Chain(index, _, values) => {
                expr(index, names);
                values.iter().for_each(|value| expr(value, names));
            }
            Expr::MapLit(entries) => entries.iter().for_each(|(key, value)| {
                expr(key, names);
                expr(value, names);
            }),
            Expr::SetLit(items) => items.iter().for_each(|item| expr(item, names)),
            Expr::If(condition, yes, no) => {
                expr(condition, names);
                expr(yes, names);
                expr(no, names);
            }
            Expr::Variant(_, _, values) => values.iter().for_each(|value| expr(value, names)),
            Expr::Match(scrutinee, arms) => {
                expr(scrutinee, names);
                for ((_, bindings), value) in arms {
                    names.extend(bindings.iter().cloned());
                    expr(value, names);
                }
            }
            Expr::Unary(_, inner)
            | Expr::Try(inner)
            | Expr::ByteLen(inner)
            | Expr::CharLen(inner)
            | Expr::Index(_, inner)
            | Expr::IndexField(_, inner, _)
            | Expr::BorrowIndex(_, inner, _, _) => expr(inner, names),
            Expr::Binary(_, left, right) | Expr::StringEqual(left, right) => {
                expr(left, names);
                expr(right, names);
            }
            _ => {}
        }
    }
    for (instruction, _) in body {
        match instruction {
            Instruction::Let(name, _, _, value) => {
                names.insert(name.clone());
                // 函数里定义的 fn 绑定到名字上（`let fact = fn(...)`）：函数体里再写 `fact(...)`
                // 就是调用这个函数值，递归因此成立。名字先进 `names`，解析时不会被当成模块函数。
                if let Expr::Lambda(params, _, body) = value {
                    // 递归调用的实参也可能引用自己，一并登记。
                    let mut inner: BTreeSet<String> = names.clone();
                    inner.extend(params.iter().map(|(name, _)| name.clone()));
                    declared(body, &mut inner);
                }
                expr(value, names);
            }
            Instruction::Unpack(bound, _, value) => {
                names.extend(bound.iter().cloned());
                expr(value, names);
            }
            Instruction::Assign(_, value)
            | Instruction::Rebind(_, value)
            | Instruction::AssignField(_, _, value)
            | Instruction::Print(value)
            | Instruction::Call(value)
            | Instruction::Fail(value)
            | Instruction::Return(Some(value)) => expr(value, names),
            Instruction::AssignIndex(_, index, value)
            | Instruction::AssignIndexField(_, index, _, value) => {
                expr(index, names);
                expr(value, names);
            }
            Instruction::If(condition, yes, no) => {
                expr(condition, names);
                declared(yes, names);
                declared(no, names);
            }
            Instruction::While(condition, nested) => {
                expr(condition, names);
                declared(nested, names);
            }
            Instruction::For(name, start, end, nested) => {
                names.insert(name.clone());
                expr(start, names);
                expr(end, names);
                declared(nested, names);
            }
            Instruction::Each(name, second, _, _, _, nested) => {
                names.insert(name.clone());
                names.extend(second.iter().cloned());
                declared(nested, names);
            }
            Instruction::Match(scrutinee, arms) => {
                expr(scrutinee, names);
                for ((_, bindings), body) in arms {
                    names.extend(bindings.iter().cloned());
                    declared(body, names);
                }
            }
            Instruction::Return(None) | Instruction::Break | Instruction::Continue => {}
        }
    }
}

pub fn run_artifact(path: &Path, args: &[std::ffi::OsString]) -> Result<()> {
    let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    let status = std::process::Command::new(path)
        .args(args)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        return Ok(());
    }
    // 与 `cargo run`、`python prog.py` 一样，原样带回程序自己的退出码，不再加一行提示。
    match status.code() {
        Some(code) => std::process::exit(code),
        None => Err(format!("program failed: {status}")),
    }
}
