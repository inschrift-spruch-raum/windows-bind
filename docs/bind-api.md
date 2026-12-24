# Windows Bind Link / Bind Filter API 清单

核验日期：2026-12-20（Asia/Shanghai）。范围：Windows 文件系统 Bind Link / Bind Filter，不含同名的网络绑定、COM 绑定、符号链接、WCI 和通用 HCS/Job/Filter Manager API。

## 结论与统计口径

- **正式 Win32 API：2 个函数。** [Microsoft Learn][ms-header] 和 [Microsoft 的 SDK 头文件][sdk-header] 只声明 `CreateBindLink`、`RemoveBindLink`，另有 1 个枚举（3 个值）。没有正式的查询、枚举或 silo/SID 参数。
- **现代 DLL：13 个具名导出。** 即上述 2 个，加上 11 个没有查到正式 Win32 契约的 `Bf*`。这 11 个中，3 个在指定的微软开源项目中有直接调用，5 个另有第三方原型，剩下 3 个确认了导出和导入符号，但没有足够证据给出完整原型。名单在本机 x64、抽样 ARM64 二进制及两版 SDK 导入库中一致；不代表历史 DLL 都有 13 个。
- **公开的驱动侧 Bind 专用交互：1 项，单列。** WDK 描述了拦截创建请求时使用的 Veto Binding ECP，涉及 1 个结构及 1 个 GUID，不是另一个可调用的用户态函数。
- **DLL 名以 SDK 和实物为准。** Learn 的 Requirements 表写 `bindlink.dll`；本机 SDK `10.0.26100.0`、`10.0.28000.0` 的 `bindlink.lib` 短导入记录实际指向 **`BINDFLTAPI.dll`**，[微软的 Rust 绑定][rs-create]也指向该 DLL。本机 x64 上两个正式函数直接由 `bindfltapi.dll` 导出，不是 PE 转发；相同目录未见独立 `bindlink.dll`。旧 `bindflt.dll` 确有其物，但不是现代 DLL 的等价别名。

## 用户态接口矩阵

证据等级：**A** = Win32 正式声明；**B** = 微软开源项目直接调用；**C** = 第三方声明 + 系统导出；**D** = 系统导出 + SDK 导入符号，没有完整的可采信原型。序号取自本机 x64 `bindfltapi.dll` 10.0.26100.10248；`@N` 来自两版 SDK 的 x86 `__stdcall` 导入修饰，仅表示参数区字节数，不证明参数类型或运行可用性。

| 序号 | 函数 | x86 `@N` | 等级 | 用途与依据 |
|---:|---|---:|:---:|---|
| 1 | `BfAttachFilter` | 8 | C | 按 DOS 路径请求附加 Bind Filter；[第三方声明][n-extra]给出可选的 `BOOL*` 输出。 |
| 2 | `BfConfigureFilter` | 8 | D | 过滤器配置相关入口；仅确认其导出和导入，不据名称推断配置内容或参数。 |
| 3 | `BfGenerateBatchedConfig` | 16 | C | 将输入配置转换为批处理缓冲区的入口；[第三方声明][n-gen]有输入、输出缓冲区及字节数。并不据此承诺配置语法。 |
| 4 | `BfGenerateMappingConfiguration` | 36 | D | 映射配置生成相关入口；与 `BfGenerateBatchedConfig` 是不同导出，未证实两者格式可互换。 |
| 5 | `BfGetMappings` | 24 | B | 查询映射；[go-winio][w-query]实际按卷调用并解析结果。另有 silo、SID 查询模式，证据见下。 |
| 6 | `BfRemoveMapping` | 8 | B | 按虚拟路径和 job 作用域移除；[go-winio][w-global]传空 job 移除全局映射，[BuildXL 历史绑定][b-abi]接收 job 句柄。 |
| 7 | `BfRemoveMappingEx` | 12 | C | [第三方声明][n-extra]在移除调用中增加 `PSID`；不能据此承诺所有 SID/作用域组合。 |
| 8 | `BfSetupFilter` | 24 | B | 创建映射；[go-winio][w-global]使用全局模式，[hcsshim][h-job]使用 silo 模式；另有排除路径参数。 |
| 9 | `BfSetupFilterBatched` | 28 | C | 第三方头文件给出的最后两个参数顺序与本机 x64 反汇编相反；以当前 DLL 为目标时，flags 后依次是路径计数和路径数组。x86 DLL 未在本机观察到。 |
| 10 | `BfSetupFilterEx` | 28 | C | [第三方声明][n-extra]给出含 `PSID` 的单映射原型；`flags` 在前，不能直接把它当作在 `BfSetupFilter` 尾部增加一个参数。 |
| 11 | `BfTrackWritesFromSilo` | 16 | D | [第三方符号研究][c-track]将其识别为 silo 映射的写入跟踪；未核实完整原型或对外的监控/读取契约。 |
| 12 | `CreateBindLink` | 20 | A | [正式 API][ms-create]：创建系统范围的虚拟路径 → 后备路径映射。 |
| 13 | `RemoveBindLink` | 4 | A | [正式 API][ms-remove]：按虚拟路径移除；有嵌套时，从最深的链接开始删除。 |

### 正式 API 的语义

- 函数签名：`HRESULT CreateBindLink(PCWSTR virtualPath, PCWSTR backingPath, CREATE_BIND_LINK_FLAGS flags, UINT32 exceptionCount, PCWSTR* const exceptionPaths)`；`HRESULT RemoveBindLink(PCWSTR virtualPath)`。SDK 用 `STDAPI` 声明，受桌面分区及 `NTDDI_WIN10_CU` 条件控制。见 [SDK 头文件][sdk-header]、[创建][ms-create]及[移除][ms-remove]。
- 创建需要管理员权限。虚拟路径为本地路径，后备可为本地或远程，均可表示文件或目录；虚拟路径的父目录必须可见。虚拟路径可原本不存在（anchorless），但此时不得配置排除路径。映射是系统范围的，移除或关机后消失；删除虚拟视图里的文件不等于移除映射。见 [Microsoft 概述][ms-overview]及[创建文档][ms-create]。
- `CREATE_BIND_LINK_FLAGS`：`NONE=0`（默认）、`READ_ONLY=0x1`（通过虚拟路径访问时限制后备对象的写入）、`MERGED=0x2`（仅目录；递归合并，名称冲突时后备内容优先，同名目录继续合并）。`READ_ONLY | MERGED` 不保证整个视图只读：原虚拟目录中仍可见的物理文件可能可写。合并是命名空间行为，不是写时复制。见 [正式 flags 文档][ms-flags]及[第三方单构建行为验证][c-merge]。

## 优先参考的微软项目

| 项目 | 核验到的调用 | 对本项目的价值与限制 |
|---|---|---|
| **BuildXL（历史）** | [原型及新旧 DLL 分支][b-abi]：`BfSetupFilter`、`BfRemoveMapping`；[DLL 常量][b-dll]区分 `bindfltapi.dll` 与 `bindflt.dll`。[实际配置路径][b-call]传入 job、flags 和排除路径；[flag 枚举][b-flags]列出 12 个非零位。 | [2023-09-29 的提交][b-remove]删除了实验性 Windows 容器代码，当前分支不能替代这份历史证据。历史 C# P/Invoke 对 flags/计数用了 `long`/`ulong`；现代 Go 绑定和 SDK x86 导入字节数支持使用 32 位 `ULONG`，不要照抄历史类型宽度。 |
| **hcsshim** | [原生声明][h-bind]直接绑定 `BfSetupFilter`；[容器初始化][h-silo]把 job 升为 silo，[作业级封装][h-job]传该句柄和 `USE_CURRENT_SILO_MAPPING`，只读时加 `READ_ONLY_MAPPING`，不传例外路径。[容器存储探测][h-support]先检查系统 DLL 是否存在。 | silo 路径的第一方参考，不是普通 job 句柄就足够。hcsshim 仓库中另有 [vendored go-winio][h-vend] 的三个入口，不能把 vendor 中的查询/删除计成 hcsshim 作业封装的直接调用。 |
| **go-winio** | [原生声明及加载][w-load]：`BfSetupFilter`、`BfRemoveMapping`、`BfGetMappings`。[全局封装][w-global]传零 job，创建默认加 `NO_MULTIPLE_TARGETS`，可加只读，准备虚拟根父路径并补卷 GUID 路径的尾部反斜杠。[查询][w-query]传卷上的路径及 `VOLUME`，不是全机查询。 | 全局创建、移除、按卷枚举的最完整第一方示例。其 [测试][w-test]要求提权和一定系统构建；不是对所有版本或环境的兼容性承诺。 |

### 可核对的原型与查询布局

下面三条是由 [hcsshim][h-bind]、[go-winio 原生声明][w-decl]和[实际调用约定][w-load]交叉得到的 C 等价声明。`HRESULT` 判断失败用符号位（`FAILED(hr)`），不是把 `GetLastError()` 当作函数的主返回值；go-winio 对 `FACILITY_WIN32` 另行提取错误码。

```c
HRESULT WINAPI BfSetupFilter(HANDLE job, ULONG flags, LPCWSTR root, LPCWSTR target,
                             LPCWSTR *exceptions, ULONG exceptionCount);
HRESULT WINAPI BfRemoveMapping(HANDLE job, LPCWSTR root);
HRESULT WINAPI BfGetMappings(ULONG flags, HANDLE job, LPCWSTR root, PSID sid,
                             PULONG sizeInOut, PBYTE outBuffer);
```

下面五条来自 [Nukem9 第三方头文件][n-extra]，参数总字节数与 SDK x86 导入表相符；**未调用验证**。本机 x64 IDA 显示 `BfSetupFilterBatched` 的最后两个参数与头文件顺序相反，RDL 采用实际 x64 读取顺序；本机没有 SysWOW64 DLL，x86 该入口暂未执行验证。指针可空性、访问权限、配置格式与失败语义不应仅凭头文件视为稳定契约。

```c
HRESULT WINAPI BfAttachFilter(LPCWSTR dosPath, PBOOL filterAttached);
HRESULT WINAPI BfSetupFilterEx(ULONG flags, HANDLE job, PSID sid, LPCWSTR root,
                               LPCWSTR target, LPCWSTR *exceptions, ULONG exceptionCount);
HRESULT WINAPI BfSetupFilterBatched(HANDLE job, PSID sid, LPVOID config, ULONG configBytes,
                                     ULONG flags, ULONG attachPathCount, LPCWSTR *attachPaths);
HRESULT WINAPI BfRemoveMappingEx(HANDLE job, PSID sid, LPCWSTR root);
HRESULT WINAPI BfGenerateBatchedConfig(LPCWSTR config, ULONG configBytes, LPVOID outBuffer,
                                       PULONG outSizeInOut);
```

`BfGetMappings` 的 [go-winio 声明][w-decl]列出 `VOLUME=0x1`、`SILO=0x2`、`USER=0x4` 三个模式。第一方直接使用的是 `VOLUME`：job/SID 为空，传卷上一个存在的路径。[charles-cty 的 Server 2025 实验][c-query]另观察到以 silo job 句柄查询及带 SID 的用户查询示例；未证实有一次列出所有卷、所有 silo 或所有 SID 的开关。

本机 `bindfltapi.dll` 的 IDA 反编译进一步恢复了当前 x64 导出的部分调用布局：`BfConfigureFilter` 接收可读写消息缓冲区和 `ULONG` 字节数；`BfGenerateMappingConfiguration` 的第 4、5 参数是根路径和目标路径，第 6、7 参数是例外路径数组及计数，第 8、9 参数是输出大小指针和由函数分配的输出缓冲区指针；其成功分配由 DLL 所导入的 UCRT `_o_free` 配对释放。`BfSetupFilterBatched` 的第 6 参数是路径计数、第 7 参数是路径数组，与固定版本第三方头文件顺序相反。x86 link probe 的 import `_o_free` 与 SysWOW64 UCRT export 相符，但本机缺少 x86 Bind DLL；因此该 Batched root wrapper 在 x86 返回 `E_NOTIMPL`。配置消息语义、其他 private ABI 版本稳定性仍未证实；RDL 命名的是已观察槽位，不代表受支持的公共原型。Safe root wrapper 对所有路径、数组和消息大小另设保守上限。

[go-winio 布局][w-layout]使用 12 字节响应头（`Size`、`Status`、`MappingCount`）、20 字节映射项（虚拟根长度/偏移、Flags、目标数、目标表偏移）、8 字节目标项（长度和偏移），字段为 32 位小端，路径数据按 UTF-16LE 读取。[Nukem9 的布局][n-layout]把 `Status` 当作 `NTSTATUS`；解析时分别校验外层返回值、响应头状态及所有计数/偏移/长度，不能把固定分配 256 KiB 当成协议上限，也不要假设空缓冲区探测对所有构建有效。

### `BfSetupFilter` 标志：名字不等于契约

[BuildXL 历史枚举][b-flags]和 [Nukem9 头文件][n-flags]列出 `NONE=0` 及以下 12 个非零位；只有部分有当前微软项目的实际用例。表中的 `BINDFLT_FLAG_` 前缀省略。

| 值 | 名称 | 证据与边界 |
|---:|---|---|
| `0x00000001` | `READ_ONLY_MAPPING` | hcsshim 和 go-winio 都实际使用。 |
| `0x00000002` | `MERGED_BIND_MAPPING` | hcsshim 有定义、BuildXL 有说明；第三方在指定构建实测合并，不是写时复制。 |
| `0x00000004` | `USE_CURRENT_SILO_MAPPING` | hcsshim 实际用于已提升为 silo 的 job。 |
| `0x00000008` | `REPARSE_ON_FILES` | 历史名称，未证实完整语义。 |
| `0x00000010` | `SKIP_SHARING_CHECK` | 历史注释有条件；[第三方单映射实验][c-flags]中所测组合被拒绝，不能将其视为通用可用位。 |
| `0x00000020` | `CLOUD_FILES_ECPS` | 历史名称，不能从普通 NTFS 映射推断 Cloud Files 行为。 |
| `0x00000040` | `NO_MULTIPLE_TARGETS` | go-winio 默认开启，并[测试][w-test]拒绝为同一根再设另一目标；不证明关闭后可任意叠加。 |
| `0x00000080` | `IMMUTABLE_BACKING` | BuildXL 注释为缓存假定；[第三方实验][c-flags]未发现它能阻止从后备路径改名，不是权限或不可变性保证。 |
| `0x00000100` | `PREVENT_CASE_SENSITIVE_BINDING` | 历史名称；第三方所测单映射并未普遍拒绝大小写敏感目录。 |
| `0x00000200` | `EMPTY_VIRT_ROOT` | BuildXL 注释涉及祖先映射，不能把名字理解为检查磁盘目录是否为空。 |
| `0x10000000` | `NO_REPARSE_ON_ROOT` | 历史名称，未证实完整语义。 |
| `0x20000000` | `BATCHED_REMOVE_MAPPINGS` | 历史名称，与批处理相关；单映射接受该位不证明删除行为。 |

补充：go-winio 源码注释提到多个目标，但它实际开启 `NO_MULTIPLE_TARGETS`；[charles-cty 的重复创建实验][c-repeat]观察到同一全局根第二次创建返回 `E_INVALIDARG`，即使启用 merged。响应格式能表达多个目标，不意味着可用重复 `BfSetupFilter` 调用把它当成通用 union/overlay 构造器。

## 版本和架构：二进制采样

按 [PE/COFF 导出表][pe]读取 DLL（未加载或执行）。[Winbindex][winbindex] 只用于定位 [Microsoft 符号服务器][sym]的源文件。表中版本值来自下载件自己的 `VS_FIXEDFILEINFO`，不是索引的版本标签：部分旧文件以时间戳和映像大小寻址，服务器实际给出的修订不同。以下是抽样，不是最低支持版本、SKU 或每个累积更新的保证。

| 实际 PE 文件版本 | 架构 | DLL 样本 | 具名导出 | 和前一类的区别 |
|---|---|---|---:|---|
| 10.0.17763.5696 | x64 | [`bindfltapi.dll`][s-17763] | 2 | 只有 `BfRemoveMapping`、`BfSetupFilter`；这是服务更新样本，不代表 1809 初始镜像。 |
| 10.0.18362.1216 | x64 | [`bindflt.dll`][s-18362a] | 2 | 旧 DLL 名，仍只有创建、移除的 `Bf*`。 |
| 10.0.18362.2158 | x64 | [`bindflt.dll`][s-18362b] | 3 | 另有 `BfAttachFilter`。 |
| 10.0.19041.1001 / 10.0.19041.2673 | x64 | [`bindfltapi.dll`][s-19041a] / [另一修订][s-19041b] | 9 | 现代矩阵去掉 `BfConfigureFilter`、`BfGenerateMappingConfiguration` 和两个正式函数。 |
| 10.0.22000.1455 / 10.0.22621.1078 | x64 | [`bindfltapi.dll`][s-22000] / [22621 样本][s-22621] | 11 | 已有全部 `Bf*`；仍未导出 `CreateBindLink`、`RemoveBindLink`。 |
| 10.0.26100.1 / 10.0.26100.3194 | x64 | [`bindfltapi.dll`][s-26100a] / [另一修订][s-26100b] | 13 | `Bf*` 仍为 11 个，新增两个正式函数。 |
| 10.0.26100.10248 | x64 | 本机 `%SystemRoot%\System32\bindfltapi.dll`（OS 构建 26300.10253） | 13 | 与上行同名同序；没有仅序号的条目或 PE 转发。 |
| 10.0.26100.9711 / 10.0.28000.3086 | ARM64 | [`bindfltapi.dll`][s-arm26100] / [28000 样本][s-arm28000] | 13 | ARM64 原生 PE 的具名接口与 x64 相同。 |
| 10.0.28000.3501 | x64 | [`bindfltapi.dll`][s-28000] | 13 | 抽样的较新 x64 构建未增加 Bind 导出。 |

本机 DLL SHA-256：`fe811a2cf877c6cf598f9f04fe00d7df0ac0f05d3587df8d60c0c56776a2e7f2`。两版 SDK 的 `Lib/<版本>/um/{x86,x64,arm64}/bindlink.lib` 导入集合去掉 x86 修饰和 ARM64EC 别名后也都是 13 个；**导入库中有名字不代表目标系统提供该架构的运行时 DLL**，本机 `SysWOW64` 下未见这两个 DLL 名。旧样本里 `BfSetupFilter` 的序号会变，兼容层应按名解析。

复核方法：在 Visual Studio Developer PowerShell 用 `dumpbin /exports "$env:SystemRoot\System32\bindfltapi.dll"` 查看 PE 导出；用 `dumpbin /all <Windows SDK 的 bindlink.lib>` 查看导入记录里的 `Symbol name` 和 `DLL name`；用 `Get-FileHash` 记录所查样本。

## 驱动侧公开接口与排除项

- WDK [Vetoing a bind link][wdk-veto]和[结构文档][wdk-ctx]公开了 `GUID_ECP_TYPE_VETO_BINDING`（`41778682-63FC-4956-86C5-2A4B79D251AF`）与 `VETO_BINDING_ECP_CONTEXT { BOOLEAN ShouldVetoBinding; }`。BindFlt 以 `IRP_MJ_QUERY_OPEN` / `FileStatBasicInformation` 发出请求；位于 BindFlt 下方的 minifilter 可在系统启动分区上否决。文档最低客户端为 Windows 11 24H2；`10.0.28000.0` WDK `ntifs.h:27464–27479` 中的声明保护宏为 `NTDDI_WIN11_GA`，不等于功能在该宏对应系统就可用。
- 本机同版本 `bindflt.sys` 无 PE 导出。Microsoft [概述][ms-overview]提及 Filter Manager 的附加与端口连接权限，但没有因此公开 BindFlt 的私有消息 ABI。通用 `FilterAttach`、`FilterConnectCommunicationPort` 等，以及驱动内部符号、私有消息码、Go/C# 包装函数，都不另计为 Bind API。

## 第三方资料如何使用

- **Nukem9**：[头文件][n-all]列 8 个 `Bf*` 原型（3 个有微软项目调用，5 个仅作第三方原型参考）；[示例][n-example]实际解析并调用的是 setup/remove/get 三个。头文件最后改动于 [2024-01-28][n-date]，[README][n-readme]关于 Bindlink 尚未发布的判断和 DLL 别名表述不适用于本次已核验的 SDK / PE。
- **charles-cty**：[固定于 2026-08-21 的版本][c-date]，正文重点是 setup/remove/get，[增补][c-exports]已经列全同样的 13 个 DLL 导出。其按卷/silo/SID 查询、合并及写入跟踪是指定构建上的观测，不是 Microsoft 支持声明。正文沿用了 Learn 的 `bindlink.dll` 表述；链接时以 SDK 实物为准。

## 对 windows-bind 的建议

全局创建和移除优先用正式 `CreateBindLink` / `RemoveBindLink`，可参考 [Microsoft Rust 投影][rs-create]和[移除绑定][rs-remove]。若必须支持旧系统、silo 或枚举，把 `BfSetupFilter` / `BfRemoveMapping` / `BfGetMappings` 做成显式的兼容后端，逐个按名探测导出；DLL 存在不等于所需功能可用。不要在支持 silo 的操作上静默回退成系统范围映射，也不要把本报告的静态导出结果当作权限、功能或 ABI 稳定性实测。批量、SID 扩展和跟踪入口可保留在清单里，在独立版本测试和确认契约之前不作为稳定公开能力。

[ms-header]: https://learn.microsoft.com/en-us/windows/win32/api/bindlink/
[ms-create]: https://learn.microsoft.com/en-us/windows/win32/api/bindlink/nf-bindlink-createbindlink
[ms-remove]: https://learn.microsoft.com/en-us/windows/win32/api/bindlink/nf-bindlink-removebindlink
[ms-flags]: https://learn.microsoft.com/en-us/windows/win32/api/bindlink/ne-bindlink-create_bind_link_flags
[ms-overview]: https://learn.microsoft.com/en-us/windows/win32/bindlink/bindlink-overview
[sdk-header]: https://github.com/microsoft/win32metadata/blob/f1ccbb0019072335b0142cc6d140127d203d034a/generation/WinSDK/RecompiledIdlHeaders/um/bindlink.h#L19-L49
[rs-create]: https://github.com/microsoft/windows-rs/blob/a4f7b2cb7c63c6bb7fc77a2affe57145be1d8c4f/crates/libs/windows/src/Windows/Win32/Storage/FileSystem/mod.rs#L237-L247
[rs-remove]: https://github.com/microsoft/windows-rs/blob/a4f7b2cb7c63c6bb7fc77a2affe57145be1d8c4f/crates/libs/windows/src/Windows/Win32/Storage/FileSystem/mod.rs#L2265-L2274
[wdk-veto]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/vetoing-a-bind-link
[wdk-ctx]: https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-veto_binding_ecp_context
[b-abi]: https://github.com/microsoft/BuildXL/blob/a6dce509f0d4f774255e5fbfb75fa6d5290ed163/Public/Src/Utilities/Native/Processes/Windows/NativeContainerUtilities.cs#L419-L494
[b-flags]: https://github.com/microsoft/BuildXL/blob/a6dce509f0d4f774255e5fbfb75fa6d5290ed163/Public/Src/Utilities/Native/Processes/Windows/NativeContainerUtilities.cs#L189-L240
[b-remove]: https://github.com/microsoft/BuildXL/commit/dca1403bb79c17b910546961d4f29cbad1c9ba62
[b-dll]: https://github.com/microsoft/BuildXL/blob/a6dce509f0d4f774255e5fbfb75fa6d5290ed163/Public/Src/Utilities/Native/Processes/Windows/ExternDll.cs#L16-L24
[b-call]: https://github.com/microsoft/BuildXL/blob/6b98a79ddfe2abd1d7a667c9166ea04f0466cce8/Public/Src/Utilities/Native/Processes/Windows/ProcessUtilities.Win.Container.cs#L264-L285
[h-bind]: https://github.com/microsoft/hcsshim/blob/0004f18842477b9473514005ea727e3306746806/internal/winapi/bindflt.go#L3-L19
[h-job]: https://github.com/microsoft/hcsshim/blob/0004f18842477b9473514005ea727e3306746806/internal/jobobject/jobobject.go#L480-L528
[h-silo]: https://github.com/microsoft/hcsshim/blob/0004f18842477b9473514005ea727e3306746806/internal/jobcontainers/jobcontainer.go#L769-L793
[h-support]: https://github.com/microsoft/hcsshim/blob/0004f18842477b9473514005ea727e3306746806/internal/jobcontainers/storage.go#L88-L101
[h-vend]: https://github.com/microsoft/hcsshim/blob/0004f18842477b9473514005ea727e3306746806/vendor/github.com/Microsoft/go-winio/pkg/bindfilter/bind_filter.go#L18-L39
[w-decl]: https://github.com/microsoft/go-winio/blob/62629cf958d03fbc744fd4b6ca1ae6a19f5a79dc/pkg/bindfilter/bind_filter.go#L18-L39
[w-load]: https://github.com/microsoft/go-winio/blob/62629cf958d03fbc744fd4b6ca1ae6a19f5a79dc/pkg/bindfilter/zsyscall_windows.go#L35-L109
[w-global]: https://github.com/microsoft/go-winio/blob/62629cf958d03fbc744fd4b6ca1ae6a19f5a79dc/pkg/bindfilter/bind_filter.go#L41-L87
[w-query]: https://github.com/microsoft/go-winio/blob/62629cf958d03fbc744fd4b6ca1ae6a19f5a79dc/pkg/bindfilter/bind_filter.go#L89-L142
[w-layout]: https://github.com/microsoft/go-winio/blob/62629cf958d03fbc744fd4b6ca1ae6a19f5a79dc/pkg/bindfilter/bind_filter.go#L145-L208
[w-test]: https://github.com/microsoft/go-winio/blob/62629cf958d03fbc744fd4b6ca1ae6a19f5a79dc/pkg/bindfilter/bind_filter_test.go#L113-L133
[n-all]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/bindfltapi.h#L28-L150
[n-extra]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/bindfltapi.h#L75-L141
[n-flags]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/bindfltapi.h#L28-L50
[n-layout]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/bindfltapi.h#L52-L73
[n-gen]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/bindfltapi.h#L143-L150
[n-example]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/example/source/main.cpp#L11-L51
[n-date]: https://github.com/Nukem9/BindFltAPI/commit/1398b9b95944384d43d38189f23799044684c522
[n-readme]: https://github.com/Nukem9/BindFltAPI/blob/b8805c05122c21e28d3139ec18a5fd445a879a9f/README.md#L1-L7
[c-date]: https://github.com/charles-cty/bindmount/commit/07f25d5eeac9200f1f1e080797677497af074a9f
[c-exports]: https://github.com/charles-cty/bindmount/blob/07f25d5eeac9200f1f1e080797677497af074a9f/docs/BindFilterAPI.md#L1281-L1292
[c-track]: https://github.com/charles-cty/bindmount/blob/07f25d5eeac9200f1f1e080797677497af074a9f/docs/BindFilterAPI.md#L1373-L1380
[c-query]: https://github.com/charles-cty/bindmount/blob/07f25d5eeac9200f1f1e080797677497af074a9f/docs/BindFilterAPI.md#L1092-L1114
[c-flags]: https://github.com/charles-cty/bindmount/blob/07f25d5eeac9200f1f1e080797677497af074a9f/docs/BindFilterAPI.md#L291-L345
[c-merge]: https://github.com/charles-cty/bindmount/blob/07f25d5eeac9200f1f1e080797677497af074a9f/docs/BindFilterAPI.md#L352-L442
[c-repeat]: https://github.com/charles-cty/bindmount/blob/07f25d5eeac9200f1f1e080797677497af074a9f/docs/BindFilterAPI.md#L473-L496
[pe]: https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#the-edata-section-image-only
[sym]: https://learn.microsoft.com/en-us/windows-hardware/drivers/debugger/microsoft-public-symbols
[winbindex]: https://github.com/m417z/winbindex
[s-17763]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/777CB4D99000/bindfltapi.dll
[s-18362a]: https://msdl.microsoft.com/download/symbols/bindflt.dll/2C6F8B179000/bindflt.dll
[s-18362b]: https://msdl.microsoft.com/download/symbols/bindflt.dll/008C65919000/bindflt.dll
[s-19041a]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/257EB6E51e000/bindfltapi.dll
[s-19041b]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/981E285A1e000/bindfltapi.dll
[s-22000]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/D65891B937000/bindfltapi.dll
[s-22621]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/1009450B37000/bindfltapi.dll
[s-26100a]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/873E992739000/bindfltapi.dll
[s-26100b]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/8C20F54139000/bindfltapi.dll
[s-arm26100]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/D4365E1F70000/bindfltapi.dll
[s-arm28000]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/BC368A816f000/bindfltapi.dll
[s-28000]: https://msdl.microsoft.com/download/symbols/bindfltapi.dll/E69A267539000/bindfltapi.dll
