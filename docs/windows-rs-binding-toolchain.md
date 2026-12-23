# Microsoft windows-rs 绑定生成工具链：RDL → WinMD → Rust FFI

核验基准：微软 `windows-rs` 仓库 `master` 在 **2026-12-21** 的提交 [`5abd961240e9125e1c1fdfae63e3afeffbb3b386`][repo-commit]。版本和生成行为按这个固定提交说明；Cargo 发布版、后续 master 或另一个 Windows SDK 可有差异。

## 结论

`windows-rs` 把两个工作分开：`windows-rdl` 读取类 Rust 的 RDL 声明并通过 `windows-metadata` 写出 ECMA-335 `.winmd`；`windows-bindgen` 读取 `.winmd`，选择 API 及其类型依赖，产生 Rust bindings。**RDL 不会直接编译成 Rust FFI，也不需要用 Bindgen 解析 RDL**。WinMD 是中间的元数据，不是机器码、目标平台对象文件或链接库。[官方 RDL 说明][rdl-readme]；[RDL Reader][reader-code]；[metadata crate][metadata-readme]。

```mermaid
flowchart LR
    H[可选：Windows SDK/WDK 头文件] --> C[windows-clang / tool-win32]
    C --> R[RDL 源文件]
    R -->|windows-rdl Reader| M[ECMA-335 .winmd]
    W[已有 WinRT/组件 .winmd] -->|windows-metadata merge| M0[合并后的 .winmd]
    M0 -->|windows-rdl Writer| RR[可审阅 RDL 快照]
    RR -->|Reader| M
    M -->|windows-bindgen + filter + style| F[Rust FFI / bindings.rs]
    F -->|include! / module| A[Rust crate]
```

中间的 RDL Writer 支持从现有 WinMD 反向生成 RDL，用于检查、筛选或版本 diff；它不是生成 FFI 的必经步骤。对用户自己维护的声明，主链就是 `RDL -> Reader -> .winmd -> Bindgen -> Rust`。[windows-rdl Writer][writer-api]。

## 三个核心 crate 与头文件前端

| crate | 当前仓库清单版本 | 职责 |
|---|---:|---|
| [`windows-rdl`][rdl-cargo] | `0.102.0` | 解析 RDL、验证声明和引用，写入 `.winmd`；也能反向读取 `.winmd` 写 RDL。 |
| [`windows-metadata`][metadata-cargo] | `0.102.0` | 低层 ECMA-335 / WinRT 元数据读取、索引、写入及合并。不是 FFI 生成器或 Windows API 运行库。 |
| [`windows-bindgen`][bindgen-cargo] | `0.104.0` | 从一个或多个 `.winmd` 产生选定的 Rust bindings。 |
| [`windows-clang`][clang-cargo]（headers frontend） | `0.101.0` | 可选地用 Clang 读取 C/C++ 头文件，投影成 RDL。不是 RDL → WinMD 或 WinMD → Rust 的必需步骤。 |

前三个核心 crate 及其 MSRV 按同一 workspace pin：`windows-rdl` / `windows-metadata` 为 `0.102.0`，`windows-bindgen` 为 `0.104.0`，Reader 和 Bindgen 可使用另一个 `windows-default 0.103.0` crate 内嵌的 `Windows.winmd` / `Windows.Win32.winmd`。[workspace pins][workspace-cargo]；[默认元数据 crate][default-code]。可选头文件前端是 `windows-clang 0.101.0`，它的 MSRV 是 Rust **1.95**，高于 RDL / Bindgen；它需要匹配的 `libclang.dll` + `windows_clang.dll`，包含路径、SDK headers 和 compiler definitions 由调用者提供。[Clang crate manifest][clang-cargo]；[Clang setup 和 flow][clang-readme]。

### 有没有官方命令行？

两个 crate 都以 library 交付。Bindgen 有一个接受命令行风格字符串的库函数 `windows_bindgen::bindgen(args)`，但它**不是** `windows-bindgen.exe` / `cargo-windows-bindgen`：对应 Cargo 包没有 `[[bin]]`，CLI 解析实现在库的 [`cli.rs`][bindgen-cli]。可以在 `build.rs` 中用 `builder()`，或写一个薄 Rust binary 调用 `bindgen([...])`。微软仓库里的 `tool-bindings` 是仓库级再生成驱动程序，不是这个 crate 对外的可执行程序。[Bindgen manifest][bindgen-cargo]；[`tool-bindings` main][bindings-tool]。

## 阶段一：写 RDL

RDL 是独立语言，语法像 Rust。常用模块映射到 WinMD namespace；`#[winrt]` 表示 WinRT 声明，`#[win32]` 表示 Win32 native 声明。支持结构、union、枚举、接口、函数、委托、属性、类型别名和常量等。语言规则和约束见 [RDL language reference][rdl-spec]。

Win32 native API 的关键写法是给函数标注 `#[library("name.dll")]`，并以 `extern fn` 声明。裸 `extern fn` 使用 system calling convention，`extern "C" fn` 使用 C calling convention；参数方向要显式标 `#[in]` / `#[out]`，可选参数可加 `#[opt]`。`#[library("library.dll", import = "OtherEntryPoint")]` 用于让 RDL / metadata 函数名映射到不同的原生入口名。函数名、DLL、调用约定、参数方向和声明类型会进入 WinMD。[RDL import 语法][rdl-import]；[import 名称与 ordinal 规则][rdl-options]；[Function 与 SAL direction 规则][rdl-functions]。

示意声明如下：

```rust
#[win32]
mod Windows {
    mod Win32 {
        mod Storage {
            mod FileSystem {
                #[repr(i32)]
                enum CREATE_BIND_LINK_FLAGS {
                    CREATE_BIND_LINK_FLAG_NONE = 0,
                    CREATE_BIND_LINK_FLAG_READ_ONLY = 1,
                    CREATE_BIND_LINK_FLAG_MERGED = 2,
                }

                #[library("bindfltapi.dll")]
                extern fn CreateBindLink(
                    #[in] virtualPath: *const u16,
                    #[in] backingPath: *const u16,
                    #[in] createBindLinkFlags: CREATE_BIND_LINK_FLAGS,
                    #[in] exceptionCount: u32,
                    #[in] exceptionPaths: *const *const u16,
                ) -> i32;
            }
        }
    }
}
```

这段示意代码**不是已验证的 Bind Link 绑定**：枚举表示、参数方向、指针深度、返回值和函数 ABI 都应逐项对照目标 Windows SDK 的 `bindlink.h` 和所选导入 DLL；这里只用于说明 RDL metadata 形状，不能直接作为生产声明。SDK 原型见 [`bindlink.h`][ms-bindlink-header]；enum 和 pointer 语法见[RDL enum rules][rdl-enums] 与[RDL language reference][rdl-spec]。

### RDL 如何变成 WinMD

1. `windows_rdl::reader()` 建立 `Reader` builder。`.input(...)` 接收单个 `.rdl` 或目录，`.input_text(...)` 可直接接收内存中的源；`.reference(...)` / `.reference_default()` 让类型名解析到外部 WinMD，但**引用定义不会复制到输出**。
2. `.output("component.winmd").write()` 读取和解析 RDL、建立本地符号索引、验证声明及 use/reference，然后使用 `windows-metadata` 的 `writer::File` 编码 ECMA-335 表，最终把 `into_stream()` 写入 `.winmd`。Reader 以目标文件 stem 作为 Assembly 名，以目标文件名作为 Module 名。错误返回带源文件和行列的 `windows_rdl::Error`。[Reader builder][reader-code]；[metadata encoding and file output][reader-encode]。
3. RDL crate 也导出 `windows_rdl::writer()`，能读一个或多个 `.winmd` 并写 canonical RDL，支持 namespace split、filters、按 header 归属 partition。适合“metadata 输入 → 可读 API 快照”；不会产生 Rust bindings。[Writer API][writer-api]；[split / partition options][writer-layout]。

## 阶段二：WinMD 如何变成 Rust bindings

最短的 Rust library API 用法：

```rust,no_run
let changed = windows_bindgen::builder()
    .input("component.winmd")
    .input_default() // component 依赖 Win32 / WinRT 标准类型时显式加上
    .output("bindings.rs")
    .sys()           // raw ABI / windows-link 风格
    .filter("Windows.Win32.Storage.FileSystem.CreateBindLink")
    .write();
```

默认无显式 input 时，Bindgen 使用内置 Win32 + WinRT 元数据；一旦提供 `.input(...)`，默认 metadata 就被替换。自定义组件通常需要 `.input_default()` 来解析 Windows 基础类型。只要显式 include 声明，签名依赖会自动带入；但只通过签名到达的接口可能只生成名字声明，不一定含可调用方法，因此要使用 COM / WinRT interface 时按 docs 明确 filter 整个接口或其成员。[Bindgen README: input 与 selection][bindgen-select]。

Filter 接受未限定符号、完整命名空间、type 或 type member；例如 `CreateBindLink`、`Windows.Win32.Storage.FileSystem.CreateBindLink` 或 namespace。`!Name` 排除；函数签名依赖自动选择。微软生成的 `windows-sys` Win32 FileSystem 文件直接发出 `windows_link::link!("clfsw32.dll" "system" fn ...)`，证实 DLL 名、调用约定和 FFI 签名由 metadata 投影成 import macro。[filter API][bindgen-filter]；[官方生成模块][generated-example]。

### 生成风格和产物布局

| Bindgen 选项/API | 生成内容 | 依赖/适用场景 |
|---|---|---|
| 默认 minimal | 最小投影；Win32 函数保持 raw 参数/API 调用；WinRT 提供默认接口基础用法。 | 使用 `windows-core`。 |
| `.sys()` / `--sys` | raw/sys 风格；不依赖 `windows-core` 的那些 traits 和 handles，link 通过 `windows-link`。 | 适合直接 FFI / 低层库；仍按函数本身的安全契约使用 `unsafe`。 |
| `.full()` / `--full` | 每类包装方法、继承 forwarders、handle ergonomics，以及满足条件的 interface implementation traits。 | 与 `.sys()` 互斥；可能需要 `windows-future` 等支持 crate。 |
| `.modules()` | 单一输出文件里按 metadata namespace 嵌套 Rust module。 | 名称跨 namespace 重复时更清晰。 |
| `.package()` / `--package` | 每个 namespace 独立文件，并生成 Cargo features。 | 必须明确 `.output(...)`；与 `.modules()` 互斥。 |
| `.extern_fns()` / `--extern` | 发出 `extern` function declaration 而不是 `link!` 宏；DLL / entry point 由调用方 import libraries 决定。 | 想控制外部链接器或 import libraries。 |

官方 README 强调：更高层的投影 **不代表**初始化 COM、移除线程前提，或替用户解决 native lifetime、ownership；`unsafe` 调用仍需满足 API 的系统契约。[style implementation][bindgen-style]；[layout and external declarations][bindgen-layout]；[FFI safety notes][bindgen-safety]。

`.write()` 返回 `bool`，表示输出创建或改变；默认在运行时 `OUT_DIR/bindings.rs`。生成器不会自动打印 `cargo:rerun-if-changed`，调用 `build.rs` 的 crate 必须声明自己读取的 RDL、WinMD、filter 文件依赖。可用 `.write_diff()` 在测试中更新并检查受版本控制的 bindings（package 输出不支持该方法）。[输出行为与 Cargo 注意事项][bindgen-output]。

## 阶段三：接进 Cargo（应用到 windows-bind workspace）

本 workspace 把 raw imports 放在 `windows-bind-sys` crate 中；RDL compiler 与 Bindgen 是 build dependencies，sys 风格还需 runtime `windows-link`：

```toml
[dependencies]
windows-link = "0.101"

[build-dependencies]
windows-rdl = "0.102"
windows-bindgen = "0.104"
```

在 `windows-bind-sys` crate 建立 `metadata/bind.rdl`，然后在 `build.rs` 中生成 `.winmd` 和 bindings。RDL Reader 返回 `Result`；Bindgen `write()` 写文件。

```rust,no_run
use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=metadata/bind.rdl");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let winmd = out.join("windows-bind.winmd");

    windows_rdl::reader()
        .input("metadata/bind.rdl")
        .reference_default()
        .output(&winmd)
        .write()
        .expect("compile RDL to WinMD");

    windows_bindgen::builder()
        .input(&winmd)
        .input_default()
        .output(out.join("bindings.rs"))
        .sys()
        .filter("Windows.Win32.Storage.FileSystem.CreateBindLink")
        .filter("Windows.Win32.Storage.FileSystem.RemoveBindLink")
        .write();
}
```

使用处：

```rust,ignore
mod bindings {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}
```

如果 RDL 命名空间是自定义 namespace，filter 需与其一致；如果手工提交生成结果，可以指定仓库内 `.output(...)` 并添加再生成测试：[official recipe][bindgen-build-script]；[interop generator test][regen-test]。默认 `write()` 不会自行安排 Cargo 对 `.winmd`/RDL/filter 的变化重新运行 build script。[官方 Build Script 示例和 check-in 方案][bindgen-build-script]。

## 微软自身如何构建大规模 Windows API 库

### Win32 / WDK 方向：SDK headers → WinMD → Bindgen

仓库 `tool-win32` 展示了比自定义 RDL 更完整的 SDK 摄取链：固定 SDK 和 WDK 版本；用 `windows-clang`、libclang 在 x86/x64/ARM64 捕获头文件，读取各架构 SDK import library 来补 DLL 所有权/导入信息；投影为按头文件分区的 RDL；用 `windows-rdl::reader()` 将 metadata RDL + 生成的 Win32 RDL 编译成 user-mode WinMD，再编译 WDK RDL，最后用 `windows_metadata::merge()` 合并并设置 assembly 名。应 review RDL diff、遗漏报告和目标架构差异。[tool-win32 入口与命令][win32-tool]；[header capture][win32-capture]；[import library ownership][win32-import]；[per-header RDL projection][win32-project]。

从仓库根目录的代码注释中给出的完整刷新命令是：

```powershell
cargo run -p tool-win32 -- --partial --sdk-imports --sdk-macros
```

这会用工具源码固定版本的 Windows SDK package；它需要仓库支持的 Windows SDK / libclang 环境，**不是**把任意 `.h` 直接交给 `windows-bindgen`。若只修改已有 RDL，`cargo run -p tool-win32 -- --compile` 会重新编译 Win32/WDK metadata。[tool-win32 flags 与 capture][win32-capture]；[编译与 merge][win32-compile]。

### WinRT 方向：Contracts WinMD → RDL diff → WinMD

`tool-winrt` 从固定 NuGet SDK Contracts 引入多个 `.winmd`，用 `windows-metadata::merge()` 合并，`windows-rdl::writer()` 按 namespace split 成可审阅的 `metadata/winrt` 文件，再用 `windows-rdl::reader()` 编译为嵌入式 `Windows.winmd`。代码注释说明重新编译 RDL 会重建 property/event/runtime-class members，所以这是语义 round-trip / 生成流程，不能假定输出二进制与原文件逐 byte 相同。[tool-winrt][winrt-tool]。

### .winmd 到正式 Rust 包

`tool-bindings` 以 `windows-bindgen::bindgen([...])` 针对多个 filter manifest 生成仓库的基础库；`tool-package` 再生成发布用 `windows` 和 `windows-sys` 包。CI 的 `bindgen.yml` 会在 Linux 运行 Bindgen 测试和这两个生成工具，再检查提交产物是否有 diff；`gen.yml` 使用 Windows runner 为 SDK / WDK 抓取工具再生成并检查。也就是说 RDL/metadata 编译与 bindings generation 是多个可独立运行的步骤，不是一个隐式宏阶段。[绑定工具][bindings-tool]；[package generator][package-tool]；[生成 CI][gen-workflow]；[Bindgen CI][bindgen-workflow]。

## 对当前 windows-bind workspace 的直接判断

1. `windows-bind` workspace 使用 edition 2024、rust-version `1.100`，高于上述 `1.93` MSRV。根包名为 `windows-bind`，raw FFI 位于 `windows-bind-sys`；后者用 `windows-rdl` 和 `windows-bindgen` 在 build script 中生成 bindings，并依赖 `windows-link`。[workspace Cargo.toml](../Cargo.toml)；[sys package manifest](../windows-bind-sys/Cargo.toml)；[build script](../windows-bind-sys/build.rs)。
2. 固定的 `windows-rs` commit 下，默认 Win32 RDL 文件列表未包含 `bindlink.rdl`，生成的 `windows-sys` `Windows.Win32.Storage.FileSystem` module 也没有 `CreateBindLink` / `RemoveBindLink`。因此不要预设当前 `windows-default` 已带入这两个 Bind Link 声明；最直接路线是自己维护少量 RDL、用 `windows-rdl` 编译，并把自定义 WinMD 加上 `.input_default()` 喂给 Bindgen。[Win32 RDL 树][rdl-tree]；[生成模块][generated-fs]。
3. `.sys()` 适合把它做成真实 DLL import 的低层 crate：RDL 用 `#[library("bindfltapi.dll")] extern fn ...`，生成输出由 `windows-link` 的 `link!` 做静态 import。该阶段只生成 Rust 声明和链接标注，不保证导入 DLL 在目标 Windows 存在、不确认 API build availability，也不提供运行时 fallback。若要支持旧 DLL 名或按名字做动态解析，需显式改成外部导入/手写 `LoadLibrary` 等机制，且不能把这种政策委托给 RDL。
4. 只要需要自定义绑定，最小、易审阅的实现结构是保留 `.rdl` 为声明来源，把中间 `.winmd` 放在 Cargo `OUT_DIR`，在 build script 里对 `.rdl` 发出精确的 rerun 声明，针对函数完整命名空间过滤，继续在调用层处理 `HRESULT`、权限、版本和安全语义。

## 一手参考索引（固定提交）

[repo-commit]: https://github.com/microsoft/windows-rs/commit/5abd961240e9125e1c1fdfae63e3afeffbb3b386
[rdl-cargo]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/Cargo.toml#L1-L20
[rdl-readme]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/readme.md#L12-L59
[rdl-spec]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/rdl.md#L1-L59
[rdl-enums]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/rdl.md#L173-L206
[rdl-import]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/rdl.md#L577-L607
[rdl-options]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/rdl.md#L672-L687
[rdl-functions]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/rdl.md#L577-L670
[reader-code]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/src/reader/mod.rs#L57-L205
[reader-encode]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/src/reader/mod.rs#L248-L345

[writer-api]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/src/writer/mod.rs
[writer-layout]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/rdl/src/writer/mod.rs#L239-L298
[metadata-cargo]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/metadata/Cargo.toml#L1-L17
[metadata-readme]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/metadata/readme.md#L1-L42
[bindgen-cargo]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/Cargo.toml#L1-L23
[workspace-cargo]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/Cargo.toml#L64-L97
[default-code]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/default/src/lib.rs#L1-L8
[bindgen-cli]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/src/cli.rs
[bindings-tool]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/bindings/src/main.rs#L1-L39
[bindgen-select]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/readme.md#L97-L129
[bindgen-filter]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/src/lib.rs#L247-L295
[bindgen-style]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/src/lib.rs#L122-L181
[bindgen-layout]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/src/lib.rs#L364-L508
[bindgen-safety]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/readme.md#L114-L128
[bindgen-output]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/readme.md#L25-L88
[bindgen-build-script]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/bindgen/readme.md#L55-L95
[regen-test]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tests/interop/build.rs#L94-L104
[generated-example]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/sys/src/Windows/Win32/Storage/FileSystem/mod.rs#L1-L22
[generated-fs]: https://github.com/microsoft/windows-rs/tree/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/sys/src/Windows/Win32/Storage/FileSystem
[rdl-tree]: https://github.com/microsoft/windows-rs/tree/5abd961240e9125e1c1fdfae63e3afeffbb3b386/metadata/win32
[win32-tool]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/win32/src/main.rs#L1-L10
[win32-capture]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/win32/src/main.rs#L133-L171
[win32-import]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/win32/src/main.rs#L204-L240
[win32-project]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/win32/src/main.rs#L269-L318
[win32-compile]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/win32/src/main.rs#L377-L413
[winrt-tool]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/winrt/src/main.rs#L1-L70
[package-tool]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/tools/package/src/main.rs#L1-L13
[gen-workflow]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/.github/workflows/gen.yml#L24-L65
[bindgen-workflow]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/.github/workflows/bindgen.yml#L24-L53
[clang-cargo]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/clang/Cargo.toml#L1-L20
[clang-readme]: https://github.com/microsoft/windows-rs/blob/5abd961240e9125e1c1fdfae63e3afeffbb3b386/crates/libs/clang/readme.md#L1-L57
[ms-bindlink-header]: https://github.com/microsoft/win32metadata/blob/f1ccbb0019072335b0142cc6d140127d203d034a/generation/WinSDK/RecompiledIdlHeaders/um/bindlink.h#L19-L49
