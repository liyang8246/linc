<p align="center">
  <img src="logo.png" width="96" alt="Linc">
</p>

<h1 align="center">Linc</h1>

<p align="center">A lightweight, native desktop client for EasyTier.</p>

<p align="center">Linc is pronounced /lɪŋk/, like <em>link</em>.</p>

## 已接入

- 进程内嵌入 EasyTier **2.7.1**（按 commit 固定 `EasyTier/EasyTier`，自带 tokio 运行时与 `NativeInstanceManager`），不是子进程也不再有演示数据。
- 添加/连接/断开/删除网络；设备列表来自真实路由表（虚拟 IP、直连/中继、延迟）；状态栏流量由各连接统计差分得到；版本号取自 `easytier::VERSION`。
- 虚拟网卡固定命名为 `Linc`（同时连接多个网络时依次为 `Linc 2`、`Linc 3`…，避免 wintun 网卡名冲突）。
- 网络与应用配置写入 `%APPDATA%\Linc\config.json`（临时文件 + 重命名原子写；解析失败先备份为 `config.json.bak`）。日志在 `%APPDATA%\Linc\logs\easytier.log`，应用内可查看、刷新、复制路径。
- Windows 启动时自动请求管理员权限。`build.rs` 从 `third_party` 复制对应架构的 [Wintun 0.14.1](https://www.wintun.net/builds/wintun-0.14.1.zip) 到可执行文件旁。发布时请附带 `wintun.dll` 和[预编译许可](third_party/WINTUN-LICENSE.txt)。
- 只使用官方 `easytier` crate 的公开 API；界面采用 CPUI 的 `App::update` + `Waker` + mpsc 处理后台快照。

## 使用

Windows 构建需要 Rust MSVC 和 Visual Studio C++ 构建工具。首次构建前用 Scoop 安装 Protobuf 和 LLVM：

```powershell
scoop bucket add extras
scoop install extras/protobuf main/llvm
```

首次构建还需将 [EasyTier 对应版本的 Packet.dll](https://github.com/EasyTier/EasyTier/tree/0d9c52b169dc2112687ddefcf571cd01d383193c/easytier/third_party) 放入 `third_party/<Rust 架构>/`（x64 选 `x86_64`）。构建时会复制到程序旁。该文件属于 Npcap，不随仓库分发，发布前请确认分发授权。

重开终端，在项目根目录运行：

```powershell
cargo run
```

首次启动会弹出 UAC（创建虚拟网卡需要管理员）。在“添加网络”中填写网络名称、密码、本机名称与节点地址即可创建并连接。列表默认监听 `tcp/udp 11010`、`wg 11011`（与官方 GUI 默认值一致）。

未实现：托盘、自动更新、界面多语言、Windows 服务模式（无窗口后台）；设置页的“开机启动 Linc”开关目前只保存状态，不写注册表或任务计划。

## Acknowledgement

Linc is built with or inspired by the following projects:

- [EasyTier/EasyTier](https://github.com/EasyTier/EasyTier): A peer-to-peer mesh VPN.
- [DEEIX-AI/cpui](https://github.com/DEEIX-AI/cpui): A native Rust UI framework with CPU rendering.
- [lucide-icons/lucide](https://github.com/lucide-icons/lucide): The icons used in Linc.

## License

[LGPL-3.0 license](https://www.gnu.org/licenses/lgpl-3.0.html)
